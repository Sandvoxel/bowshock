# Base drag and the drag deficit on real rockets: evidence, decision, numbers

Made 2026-12-09; the change it supports is `docs/aero-changelog.md` entry 20 (the base law of `crates/bowshock-sim/src/aero/base.rs`, and the `CD0` rows of `agardb-dstg-twt` as reference only). `--sealed` was never run and no tolerance was touched.
`[INFERENCE]` marks a conclusion that is not a direct reading. "Old" is the base law before entry 20 (Hoerner's 0.029 with Barrowman's bridge); "new" is the law of entry 20.
What can be reproduced from the repository and what cannot is in section 9.

## 1. Answer

1. **Base drag is not the cause of the apogee excess, and Bowshock's subsonic base level should not be raised to the other programs' level.** Four independent kinds of measurement reject a base term of the size OpenRocket uses (`0.12 + 0.13 M²`, Fleeman):
   * free-flight base pressures of finned bodies (Hart, Peck): that law is 33-82 % above them at Mach 0.7-0.9 (section 3);
   * free-flight and range total drag in the registry, whose base no sting touched: with that law the total CD0 is +28 % high below Mach 0.8 and +40 % at Mach 0.8-0.95, every configuration the same sign (section 2.3);
   * the coast of the one weighed airframe (HMC Adventurer, re-reduced here from the raw logs): measured / Bowshock = 1.00, 1.00, 0.95, 0.89 on four flights; with that law the model would be 15-29 % too draggy on all four (section 4);
   * the 13 subsonic flights with a recorded launch weight, all three programs on the altimeter's datum: Bowshock 5.4 % / +1.2 %, OpenRocket 7.6 % / −4.0 %, RASAero II 5.7 % / −5.5 % (section 6.5). On those flights the other two programs have too much drag.
2. **The sting hypothesis is half right.** A rear sting does raise the subsonic base pressure (40-44 % less suction in Hart's flight test, 16-25 % with a long thin sting), and Hoerner's constant 0.029 rests on sting-mounted and supersonic data. But the registry's base-drag evidence was never sting data: 10 of its 13 `CD0` configurations are free flight, range or coast (section 2). So the registry verdict "the model is not low subsonically" stands; it did not come from stings.
3. **What the base-pressure data do support is a different change, and it is small:** the subsonic level is higher than Hoerner's (`K` = 0.037-0.050 against 0.029, bodies of fineness 11 with nothing behind the base) and it is level to Mach 0.9, where Barrowman's bridge (the old model) rises from Mach 0.5. Entry 20 does that: `C_DB = 0.040 / sqrt(C_fB)` to Mach 0.9, then a rise to the unchanged Mach 1 value. It passes every gate but closes little:

   | | old | new |
   |---|---|---|
   | registry, drag LOCO rms (log, training; same rows) | 0.2247 | **0.2222** |
   | registry CD0, Mach 0.8-1.2, training (287 points): mean error / rms z | 16.6 % / 6.32 | **15.2 % / 5.97** |
   | registry CD headline rms z, training / holdout (same rows) | 6.683 / 6.260 | 6.541 / **6.185** |
   | flights, training (20): mean \|e\| / bias | 6.42 % / +4.46 % | 6.54 % / +4.45 % |
   | flights, holdout (22), evaluated once | 10.24 % / +8.09 % | **9.83 % / +7.41 %** |
   | seven `.ork` flights, scorecard headline | 13.5 % / +13.4 % | 12.8 % / +12.7 % |
   | seven `.ork` flights, like-for-like minus OpenRocket | +6.7 % | +6.1 % |
   | same, minus RASAero II at 30.5 µm | +3.8 to +8.1 % (mean +6.0) | +3.4 to +8.0 % (mean +5.4) |
   | coast Cd, measured / model: Adventurer (2 straight flights), Hyperion, Prometheus | 1.00, 1.00, 1.10, 1.05 | 1.00, 1.00, 1.05, 1.02 |

   With the twelve sting-disturbed `CD0` rows of `agardb-dstg-twt` reference only (section 2.2; a change of the data, not of the model) the training numbers are: LOCO 0.2142, CD0 at Mach 0.8-1.2 13.6 % / 3.11 (278 points), CD headline 5.628.

4. **The "coast drag is too low" numbers do not survive a second reduction.** Adventurer is 1.00 (not a deficit). E190 cannot be reduced to better than ±20 %: the same logs give 0.80-0.92 or 1.15-1.26 depending on which instrument supplies the speed. Itzamna's 1.28 is the headline finish rule (20 µm on a rocket whose file says 150-500 µm; at the file's finishes it is 0.75-0.93). Hyperion (+10 %, +5 % with the new law) is flat in Mach (friction-like, not base-like), its mass is unknown and its air brakes were not logged. Prometheus at its sourced mass is +5 % on average with the wrong Mach slope (section 4).
5. **What is left of the flight bias is not a clean-body drag term** `[INFERENCE]`: the weighed airframe is +6.6 % in apogee with a coast drag that matches, so its error is made before burnout (measured speed 0.5 s after burnout 0.6-4.2 % below the model's) and by trajectories the scorecard does not fly; the `.ork` flights have unknown flown mass. Published excrescence allowances are 5-9 % of friction for a 6 in rocket and 10-16 % for a 54 mm one, most of it rail buttons, which Bowshock already charges when the file has them (section 5).

## 2. Tunnel evidence for base drag: which registry cases constrain it, and how they were mounted

Audit of all 45 case folders, one row each with the mount, the sting diameter, how the base term of the data arose and the passage that says so: `docs/research/aero/registry-mounts.csv`.

### 2.1 Mounting

| group | cases | base in the scored drag rows |
|---|---|---|
| **free flight, range or flight coast** (nothing behind the base) with `CD0` | training: `a53d02-ames-f10-finned-bodies` (range, Mach 0.6-10), `basic-finner` (+ DREV high Mach), `hart-rm-l52e06-finned-body` (0.68-1.41), `stoney-l53i01-fineness`, `stoney-l53k17-nose-shapes` (0.8-1.25), `stoney-r100-cfg74-77-106-109` (0.8-2.1), `violent-agreement-i216-coast` (0.55-1.47); holdout: `cone-finned-body-rm-l54a27` (0.70-1.26), `rm10-naca-tn3320` (0.87-3.3); sealed: three more | measured, undisturbed |
| **rear-sting tunnel with `CD0`** | `agardb-dstg-twt` (12 rows, Mach 0.50-1.19, sting size not printed), `agardb-naca-tn3300` (3 rows, Mach 1.62-2.41: forebody plus a base measured in a separate test on a 0.375 d hollow sting), `rm10-naca-l52j23a` (2 rows, Mach 1.62, sting shield 0.49 d) | sting-affected |
| **rear-sting tunnel, base removed** (`CA_nobase`) | AEDC, Allen 2001 ×3, Allen 2005, Arcas ×4 (sting 0.68 of the base), Blue Scout, delta4fin, sounding stage, store, TM X-2774, Trailblazer, AGARD-B T-38 | none: says nothing about base drag |
| no drag rows | 10 cases | none |

* Every tunnel model of the registry is on a rear sting; there is no strut or wing-tip mount with scored drag.
* No scored `CD0` row is really base-removed. Hazard found: in `delta4fin`, `store`, `trailblazer2` and `agardb-t38` the `raw.csv` calls base-removed values `CD0` (the scored `data.csv` labels are right). `aerobee-150a` (sealed) is labelled base-included with no source saying so.
* **Below Mach 0.55 nothing in the registry constrains base drag** (the Violent Agreement rows at Mach 0.30-0.50 are reference only).

### 2.2 What a sting does to the base pressure (five reports read; numbers off the figures)

| source | model, sting | result |
|---|---|---|
| Hart, NACA RM L52E06 (1952), [NTRS 19930087048](https://ntrs.nasa.gov/citations/19930087048): **free flight**, the same 5 in ogive-cylinder with and without a rear sting | sting 0.6 of the base diameter, 2.4 diameters long, then a 14° flare | rim `Cp_b` −0.172 → −0.098 at Mach 0.8 (43 % less suction), −0.172 → −0.100 at 0.9, 25 % at 1.05, 8 % at 1.10, none above 1.15 |
| Lee & Summers, NACA RM A57I09 (1957), NTRS 19930089881: tunnel, ogive-cylinder, turbulent, reference = side support | diameter 0.25-0.75, length to the flare varied | long sting, Mach ≤ 0.95: base drag −16 to −25 % at 0.25 d, −3 to +3 % at 0.75 d; a short sting (2.2 d): −20 % at Mach 0.6, −65 % at 1.0; critical length 5.5 d; from Mach 1.0 a sting ≥ 0.5 d *raises* base drag 20-60 %; forebody drag unchanged within 0.005 |
| Tunnell, NACA RM A54K16a (1955), NTRS 19930088478: boat-tailed wing-body | 0.86-0.93 d | `Cp_b` +0.03 to +0.04 at Mach 0.6-0.95 for the fatter sting; not converged at 4.6 d length; forebody chord force changes too |
| Cahn, NACA Report 1353 (1958), NTRS 19930091015: boat-tailed afterbodies, Mach 0.8-1.1 | 0.75 d | a cylindrical sting always raises `Cp_b` (direction only transfers) |
| Love, NACA RM L53K12 (1954), NTRS 19930088012, with Perkins and Chapman at Mach 1.5-2.9 (secondary) | | annulus suction flat to 0.4 d, growing beyond |

Reading: at Mach ≤ 0.9 a sting-mounted base reads 15-25 % too little drag with a long thin sting and 40-65 % too little with a short or thick one; from Mach 1 the sign reverses `[INFERENCE from the table]`. No measurement of a cylindrical base with and without sting exists below Mach 0.6 in what was read. The AGARD and AEDC reviews of support interference (AGARD-R-601, AGARDograph 336, AEDC-TR-76-40, -79-89) were **not read**.

The registry shows the same thing in its one subsonic sting `CD0` case: the DSTG AGARD-B model's own measured base drag (in `raw.csv`) is 0.123-0.130 at Mach 0.5-0.6, then *falls* to 0.061 at Mach 0.90 and 0.033 at 1.00, where every free-flight base rises to 0.20-0.24. Its `CD0` rows at Mach 0.8-1.2 (model +64 to +77 % "high") measure the sting, not the model `[INFERENCE]`. **The 12 `CD0` rows of `agardb-dstg-twt` are reference only since entry 20** (its `CA_nobase` rows are unaffected and stay scored).

### 2.3 The base-drag evidence re-scored on undisturbed bases only

Training configurations, `CD0`, configurations weighted equally; mean signed error / mean |error| in percent of the measured total. "Fleeman" is the old model with every body base at `0.12 + 0.13 M²` (`0.25/M` above Mach 1); "K 0.029 level" is the new Mach shape with Hoerner's own constant.

| free flight / range only | configurations / points | old | Fleeman base | K 0.029, level to 0.9 | **new** (K 0.040) |
|---|---|---|---|---|---|
| Mach < 0.8 | 4 / 19 | +2.5 / 14.0 | **+27.9 / 29.7** | −2.8 / 16.2 | +5.9 / 15.2 |
| 0.8-0.95 | 6 / 76 | +13.7 / 14.1 | **+40.1 / 40.1** | +2.2 / 11.4 | +9.1 / 9.6 |
| 0.95-1.2 | 7 / 202 | +1.0 / 10.2 | +9.5 / 14.3 | −0.2 / 9.4 | +0.4 / 9.6 |
| ≥ 1.2 | 8 / 159 | −2.3 / 12.1 | −2.3 / 10.0 | −2.3 / 12.1 | −2.3 / 12.1 |

| sting tunnels only | | old | Fleeman | K 0.029 | new |
|---|---|---|---|---|---|
| Mach < 0.8 (DSTG) | 1 / 3 | +5.9 | +33.3 | +1.9 | +14.8 |
| 0.8-0.95 (DSTG) | 1 / 4 | +76.8 | +117.8 | +50.4 | +63.8 |

Per configuration, mean error of the total CD0 in percent (old → new, [Fleeman]):

| configuration | Mach < 0.8 | 0.8-0.95 |
|---|---|---|
| Hart finless (free flight) | −5.7 → −0.5 [+27.9] | +10.1 → +1.8 [+41.6] |
| Hart finned | +4.2 → +7.7 [+27.3] | +10.8 → +6.4 [+32.5] |
| A53D02 basic (range) | 0.0 → +4.7 [+23.1] | +7.9 → −0.1 [+32.4] |
| Stoney fineness 10.6 / 12.1 / 8.9 | – | +3.1 → −0.3, +4.6 → +0.5, +9.6 → +2.8 [+31 to +38] |
| Stoney nose shapes (8 bodies) | – | −0.9 … +9.7 → −1.4 … +8.8 [+17 to +29] |
| Violent Agreement coast | +31.1 → +34.1 [+64.5] | +31.0 → +24.9 [+65.8] |

* **Free-flight totals leave no room for a Fleeman-size base.** The model is already at or above the free-flight totals below Mach 0.95; the larger base makes every configuration 17-66 % high.
* The free-flight totals alone would choose `K` nearer 0.029 than 0.040 (bias −2.8 and +2.2 against +5.9 and +9.1). They are not a clean test of the base term: the polished NACA models were partly laminar (Hart says so: fore drag 0.072-0.080 measured, 0.10 in the fully turbulent model), and on Violent Agreement the model's friction and fins alone (0.244 at Mach 0.55) exceed the measured total (0.232), so its error is not base drag at all. This is why the constant is taken from the base pressures themselves (section 3), and it is the main uncertainty of the patch.

## 3. Free-flight base-drag data against Bowshock's base model

Data: `docs/research/aero/base-pressure-no-sting.csv` (89 rows: source, case, mount, Mach, `−Cp_b`, uncertainty, Reynolds number, geometry, how it was read). All coefficients on the base area.

**Sources read.** Hart, NACA RM L52E06 (registry digitisation of Figs. 6-8, re-read within 0.005). Peck, NACA TN 3372 (1955) = RM L50I28a, NTRS 19930084618, Figs. 11-12 (±0.008): the same 5 in fuselage, four fins, closed flat base, two flights. Jackson, Rumsey & Chauvin, NACA TN 3320 (1954), NTRS 19930084086, Fig. 9: RM-10, boat-tailed to 0.607 d. Powers, Huffman & Fox, NASA TP-2638 (1986), NTRS 19880004917, Tables 3a and 4a: a fineness-10.9 body on a side strut in the Langley 7×10 ft tunnel (tripped, no sting) and the same body on the tail of an F-111. Love, NACA TN 3819 (supersonic, fins). Hoerner ch. III fig. 37 and ch. XVI figs. 2 and 4 (page images). Saltzman, Wang & Iliff, AIAA 99-0383, NTRS 19990052613. **Not obtained:** Faro's Bumblebee report 106, Charters & Turetsky BRL 653, Spahr & Dickey TN 2360, Stoney's data sheets. **No free-flight base pressure below Mach 0.65 was found anywhere.**

| case (`C_fB` = Bowshock's turbulent body friction on the base area) | Mach | measured `−Cp_b` | old | new | Fleeman |
|---|---|---|---|---|---|
| **Hart C, finned, free flight** (hollow base, area-weighted), `C_fB` 0.10 | 0.70 | 0.117 | 0.109 (−7 %) | 0.125 (+7 %) | 0.184 (+57 %) |
| | 0.80 | 0.117 | 0.124 (+6 %) | 0.127 (+9 %) | 0.203 (+74 %) |
| | 0.90 | 0.124 | 0.151 (+22 %) | 0.127 (+2 %) | 0.225 (+82 %) |
| | 0.95 | 0.144 | 0.173 (+20 %) | 0.148 (+3 %) | 0.237 (+65 %) |
| **Peck A, finned, free flight** (closed flat base; edge 0.127-0.133, centre 0.145-0.152; 0.64 / 0.36 weighted) | 0.70 | 0.139 | 0.109 (−22 %) | 0.125 (−10 %) | 0.184 (+33 %) |
| | 0.80 | 0.134 | 0.124 (−7 %) | 0.127 (−5 %) | 0.203 (+52 %) |
| | 0.90 | 0.137 | 0.151 (+10 %) | 0.127 (−7 %) | 0.225 (+64 %) |
| | 0.95 | 0.152 | 0.173 (+14 %) | 0.148 (−3 %) | 0.237 (+56 %) |
| **Hart A, finless, free flight** (part laminar) | 0.70 | 0.156 | 0.109 (−30 %) | 0.125 (−20 %) | 0.184 (+18 %) |
| | 0.80 | 0.155 | 0.124 (−20 %) | 0.127 (−18 %) | 0.203 (+31 %) |
| | 0.90 | 0.155 | 0.151 (−3 %) | 0.127 (−18 %) | 0.225 (+45 %) |
| **TP-2638, finless, strut-mounted tunnel**, tripped, `C_fB` 0.09-0.11 | 0.30 | 0.153 | 0.085 (−44 %) | 0.123 (−20 %) | 0.132 (−14 %) |
| | 0.50 | 0.158 | 0.095 (−40 %) | 0.127 (−19 %) | 0.152 (−3 %) |
| | 0.71 | 0.162 | 0.114 (−30 %) | 0.127 (−21 %) | 0.186 (+15 %) |
| | 0.82 | 0.172 | 0.131 (−24 %) | 0.127 (−26 %) | 0.207 (+21 %) |
| **RM-10 full scale, free flight**, boat-tail to 0.607 d, fins (registry vehicle), `C_fB` 0.22 | 0.90 | 0.051 | 0.094 (+84 %) | 0.077 (+51 %) | 0.225 (+342 %) |
| | 0.95 | 0.094 | 0.107 (+14 %) | 0.089 (−5 %) | 0.237 (+152 %) |

What the data say:

* **Level.** `K = C_DB sqrt(C_fB)` with nothing behind the base: 0.037 (Hart C), 0.043 (Peck A), 0.049 (Hart A), 0.050 (TP-2638 strut). Hoerner's own plotted points (fig. 37, 15 read): 0.028 ± 0.004, and they are wind-tunnel fuselages (AVA, DVL), projectile models, and cone-cylinders at Mach > 1 in a spark range or on a sting. The clean subsonic sets are 1.3-1.7 times Hoerner's constant, which is the size of the sting effect of section 2.2 `[INFERENCE: the two are consistent; Hoerner's supports were not checked one by one]`.
* **Mach number.** Level from Mach 0.7 to 0.9 in free flight (Hart C 0.117, 0.117, 0.124; Peck A 0.139, 0.134, 0.137; Hart A 0.156, 0.155, 0.155); +5 % from Mach 0.3 to 0.71 on the strut; the rise starts at Mach 0.90-0.93, is a quarter of the way to the Mach 1 value at 0.95 (0.26, 0.21, 0.14; RM-10 0.52) and peaks at Mach 1.0-1.05. Barrowman's bridge rises from Mach 0.5 (×1.6 at Mach 0.8, ×2.1 at 0.9 on Hyperion): not seen in any set.
* **Fins.** Thin plate fins at the base *lower* the subsonic base suction (Hart A → C: −0.039 at Mach 0.7, −0.031 at 0.9); thick circular-arc fins raise it supersonically (Love fig. 33, tunnel: +0.075 for 5 % fins at Mach 1.5). No subsonic data for thick fins.
* **Against Fleeman:** right for a *finless* body of fineness 11 at Mach 0.3-0.5 (−14 %, −3 %), +15 to +45 % high for it at Mach 0.7-0.9, and +33 to +82 % high for the finned bodies. `[INFERENCE]` Its `0.12` is the base of a short clean body; its `+0.13 M²` is not in the measurements.
* **Not tested:** that the level falls as `1/sqrt(C_fB)` for a longer body. Every clean set has fineness 11. Hoerner's ch. XVI fig. 4 gives the exponent −0.44 on fineness at Mach 1.5-1.8 (0.18 at fineness 5, 0.10 at 19). A fineness-20 rocket gets 0.085 at Mach 0.3 from the new model, 0.056 from the old one, 0.132 from Fleeman; the only measurements on long rockets are the coast totals of section 4.
* **Contrary or unusable:** a free-flight finned-body curve in Hoerner's ch. XVI fig. 2 (Faro; body unknown, read ±0.01 off a small plot) runs 0.053 at Mach 0.5 to 0.106 at 0.95, low and rising; the F-111 tail-mounted body reads 0.035-0.055 (the report blames the tail's recompression flow); flight vehicles with large truncated bases (X-15, lifting bodies, Shuttle; Saltzman) need `K` = 0.07-0.10. Boat-tailed RM-10 is over-predicted at Mach 0.9 by both models (0.01 in CD on the frontal area).

## 4. Coast logs: the Cd excess by term

### 4.1 The weighed airframe, re-reduced from the raw logs

`docs/research/flight-bias-cause.md` quotes Adventurer coast ratios of 1.01-1.02 from scripts that were not kept. Reproduced here independently: `tools/flight-comparison/coast-logs/hmc_adventurer.py` writes the measured Cd by Mach bin (`coast_hmc-adventurer-2022-*.csv`) from the course's logs (<https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html>). The model's Cd in the same bins is the scorecard's flight of the fixture, sampled by a scratch dump that is not kept.

* Axial specific force = the Teensy logger's ICM-20948 axial channel, which in the coast is −D/m with no attitude needed. Zero offset checked twice per flight: on the pad (−0.008 to −0.023 g) and in free fall at apogee (−0.016 to −0.038 g, less 0.003 g of real drag); the mean is used, the half-difference (0.004-0.008 g) is 1 % of D/m at Mach 0.5 and 3 % at 0.3.
* Speed by integrating the point-mass equations *backward* from apogee (pressure minimum; horizontal speed there from the GPS), so the boost, where the sensor saturates, is not used. Density from the logged static pressure and the fixture's temperature. Mass: the weighed 2.04 kg plus the motor's burnt-out mass.
* Checks: speed 0.5 s after burnout 0.6 to 4.2 % below the model's; inertial and barometric heights agree to 8-95 m over the coast; taking the speed from the barometer instead gives 0.98-1.03 at Mach 0.25-0.55 on the two straight flights.

Measured Cd and measured / model by Mach bin (flight of 10 Jun 2022, J530; full tables `coast_hmc-*.csv`):

| Mach | 0.325 | 0.425 | 0.525 | 0.625 | 0.725 | 0.775 | 0.825 | 0.875 | 0.925 |
|---|---|---|---|---|---|---|---|---|---|
| measured Cd | 0.559 | 0.543 | 0.539 | 0.536 | 0.532 | 0.528 | 0.522 | 0.534 | 0.564 |
| old model (friction 0.36, fins 0.15, base 0.027-0.061) | 0.543 | 0.540 | 0.538 | 0.535 | 0.533 | 0.533 | 0.533 | 0.538 | 0.546 |
| measured / old | 1.03 | 1.01 | 1.00 | 1.00 | 1.00 | 0.99 | 0.98 | 0.99 | 1.03 |
| measured / new | 1.01 | 0.99 | 0.99 | 0.99 | 1.00 | 1.00 | 0.99 | 1.02 | 1.06 |

| flight (all at the weighed mass, 20 µm) | measured / old, Mach 0.3-0.95 | measured / new | measured / (old with a Fleeman base) |
|---|---|---|---|
| 2022 J530-a | 1.004 (sd 0.015) | 1.003 (0.021) | 0.87 |
| 2022 J825R | 1.005 (0.007) | 1.001 (0.019) | 0.87 |
| 2022 J530-b (arced; two bad bins) | 0.953 | 0.952 | 0.83 |
| 2022 J570W (Mach 0.3-0.85) | 0.89 | 0.89 | 0.78 |
| 2021 J510W (Teensy log; apogee offset less certain) | 1.02-1.08 backward, 0.93-0.95 with the barometer's speed | | |
| 2021 J530 (weathercocked) | not resolved (0.88-1.10 with the apogee time) | | |

* The weighed airframe has **no coast-drag deficit**: 1.00, 1.00, 0.95, 0.89. The J570W flight is 11 % *below* the others with the same reduction; no cause was found (its boost does not show extra mass), so the flight-to-flight scatter of this measurement is about ±5 %, not ±1 %.
* Two-term fit of the measured Cd to `kF × (friction + fins) + kB × base` (old model terms): J530-a `kF` 1.02 ± 0.02, `kB` 0.75 ± 0.21; J825R 0.98 ± 0.01, 1.33 ± 0.11. A Fleeman base needs `kB` ≈ 3.2. The base is boat-tailed here (1.844 / 2.264 in) and only 5-9 % of the Cd, and the level trades against the 20 µm roughness, so this test bounds the base at about ±30 % of the model's, no better.
* Mach shape: the measured Cd falls 4 % from Mach 0.3 to 0.8 and rises from 0.875. The old model follows it slightly better on these four flights (ratio slope −0.06 to +0.03 per Mach) than the new one (0.00 to +0.11): the bridge's rise happens to stand in for whatever rises above Mach 0.85 on this airframe.

### 4.2 The `.ork` flights (tables of `tools/flight-comparison/coast-logs`, against the scorecard's headline flight)

| flight | mass used | measured / old by Mach | mean | measured / new | with a Fleeman base | shape |
|---|---|---|---|---|---|---|
| Hyperion-II (Blue Raven velocity vector) | fixture (unknown flown mass) | 1.04, 1.06, 1.14, 1.13, 1.10, 1.08, 1.07, 1.04 (Mach 0.375-0.725) | 1.10 | 1.05 | 0.89 | measured flat (0.40-0.41 from Mach 0.475 to 0.725); fit `kF` 1.24 ± 0.21, `kB` 0.4 ± 0.9 |
| Prometheus (TeleMetrum axial accelerometer) | sourced 13.93 kg dry | 1.25 (Mach 0.325), 1.09 (0.525), 1.04 (0.625), 0.99 (0.725), 0.93 (0.825), 0.90 (0.875) | 1.05 | 1.02 (1.16 → 0.95) | 0.85 | measured flat within 1 % from Mach 0.525 to 0.875 (0.357-0.365); the model rises 22 % there (base +0.045, fins +0.038) |
| Itzamna (GPS velocity vector, 23-75° off vertical) | fixture | 1.22-1.41 (Mach 0.425-0.875) | 1.29 | 1.28 | 1.08 | at the `.ork`'s own finishes (150-500 µm) it is 0.75-0.93 (`docs/flight-comparison.md` §3.3) |
| UND ×4 | | noise-limited | | | | |

* **Hyperion's excess is friction-like, not base-like**: flat in Mach, and the same as a finish between the 20 µm headline and the file's 60 µm (0.93-0.94 at 60 µm). The log's own cross-check (TeleMega axial accelerometer) is 15-25 % *lower* than the vector method, which contains induced drag (logged tilt 10-20° off the velocity); the flown mass is unknown (Cd scales with it) and the air brakes were not logged. Not a measurement of a clean-body deficit.
* **Prometheus says the model's rise from Mach 0.5 to 0.9 is not there.** Half of the model's rise is the base bridge (removed by the new law: slope −0.55 → −0.31 per Mach); the other half is in the fin term, whose only subsonic Mach-dependent part for this airfoil section is the leading-edge pressure term `(1 − M²)^−0.417 − 1` (Niskanen eq. 3.89) `[INFERENCE: identified from the code, not isolated by a run]`. It was checked against data next (section 8; `docs/aero-changelog.md` entry 21 charges an airfoil's leading edge on its nose circle, after which Prometheus's ratio is level in Mach); Hyperion's fins have the same section.
* **Itzamna's 1.28 is the finish rule**, not the model: the headline flies 20 µm on a rocket whose design file says unfinished and rough.

### 4.3 E190: not resolvable

Re-reduced from the AIM XTRA logs with the same method. The accelerometer reads −0.05 to −0.06 g in the second before ejection on all six flights and 0.996-1.008 g on the pad, and the GPS loses lock in flight, so neither the zero nor the horizontal speed at apogee is known. With the pad zero and the speed integrated back from apogee: measured / model = 0.80-0.92. With the same acceleration and the barometer's speed: 1.15-1.26 at Mach 0.45-0.65. The inertial and barometric heights disagree by up to 290 m over the coast. `flight-bias-cause.md` got 1.09-1.34 with an offset fitted to close the whole flight. **The E190 coast ratio is unknown to ±20 %; it is not evidence either way.** (The fixtures also omit two thermistor-mount plates, 3 mm × 20 mm frontal each, 9 % of the reference area: +0.04 to +0.07 in Cd, 5-9 % `[INFERENCE from Hoerner's bracket coefficients, section 5]`.)

### 4.4 Excess by term

| flight | excess over the headline model | base | friction / finish | fins | excrescences, other |
|---|---|---|---|---|---|
| Adventurer (weighed) | 0 ± 5 % | within ±30 % of the model's base | degenerate with base at the 3 % level | – | none needed although the file has no rail buttons |
| Hyperion | +10 % (+5 % new) | not indicated by shape | the whole excess fits a 35-40 µm finish `[INFERENCE]` | – | air brakes, induced drag, mass: not separable |
| Prometheus (sourced mass) | +5 % mean; +25 % at Mach 0.33, −10 % at 0.875 | too steep in Mach (fixed by the new law) | – | leading-edge term too steep in Mach | low-Mach end sensitive to the accelerometer zero |
| Itzamna | +28 % at 20 µm, −7 to −25 % at the file's finish | – | all of it | – | tilt |
| E190, UND | unresolved | | | | |

## 5. Other candidates: excrescences and roughness

Worked on two example rockets at Mach 0.5, 1500 m (ΔCd on the reference area; low / central / high) `[INFERENCE: arithmetic from the published coefficients]`:

| item, source | 6 in rocket (smooth friction Cd 0.230) | 54 mm rocket (0.347) |
|---|---|---|
| two rail buttons (Hoerner ch. V eq. 9-12 and fig. 13; Young & Paterson, AGARDograph 264 §4.2.3: `C_D` ≈ 0.45-0.47 on the frontal area at free-stream q) | 0.008 / 0.011 / 0.024 (1515 size) | 0.032 / 0.043 / 0.096 (1010 size) |
| joint steps, 0.5 mm × 3 and 0.3 mm × 2 (AG-264 §4.3.1; Czarnecki & Monta, NASA TN D-3519: 0.15-0.25 on the step area for a 0.53 mm step on an ogive-cylinder, Mach 0.7-0.9) | 0.002 / 0.004 / 0.007 | 0.003 / 0.004 / 0.008 |
| proud screw heads, 12 and 6 (Hoerner fig. 14) | 0.001 / 0.002 / 0.005 | 0.002 / 0.004 / 0.010 |
| vent holes, gaps, fin-root junction, 0.3° cant | each < 0.001 (junction ≤ 0.005) | same |
| waviness (AG-264 §4.3.4; weakly supported) | 0 / 0.004 / 0.023 | 0 / 0.005 / 0.035 |
| **total** | **0.011 / 0.020 / 0.065 = 5 / 9 / 28 % of friction** | **0.036 / 0.057 / 0.156 = 10 / 16 / 45 %** |

* Rail buttons are most of it and Bowshock already charges them where the file has them, at about 0.7 on the frontal area at Mach 0.3-0.5 for a 1515 button on a 6 in rocket (Gowen & Perkins cylinder × 0.85 × the boundary-layer dynamic pressure; hand arithmetic from `aero/drag.rs`), above the published 0.45-0.47. Not in the model: joint steps, screw heads, waviness: **about 2-4 % of the Cd of a 6 in rocket** (central), up to 10 % at the high end.
* Shape against Mach: the sum of discrete items is a near-constant offset (+17 % from Mach 0.3 to 0.9 while friction falls 21 %); a Fleeman base rises 73 %. Only roughness above the admissible height rises fast with Mach.
* Roughness: published sand-grain heights are 5-6 µm for carefully sprayed paint, 10 µm average camouflage, 20-30 µm mass production (Hoerner ch. V table A; Missile DATCOM Table 5). Admissible height `100 ν/U` is 20 / 10 / 5 µm at 5e6 / 1e7 / 2e7 per metre. The 20 µm default therefore already costs up to +9 / +19 / +37 % of friction at Mach 0.3 / 0.5 / 0.9 on a 3 m rocket (Hoerner's step model `max(smooth, 0.032 (k/L)^0.2)`, an upper bound). Aircraft practice (Hoerner Me-109: roughness and imperfections 45 % of smooth friction; AG-264: 3.5 % of cruise drag for the C-5 to 10-20 % for fighters) is of the size of that 20 µm allowance plus the discrete items.
* No measured rail-button or lug drag on a rocket body was found at any Mach number.
* Verdict `[INFERENCE]`: excrescences explain a few percent of Cd on a clean build, not the +13 % of the `.ork` flights; and the one airframe with a measured coast (Adventurer, no buttons in its file) needs none.

## 6. The change, and how it scores

### 6.1 What changed (`crates/bowshock-sim/src/aero/base.rs`; `docs/aero-changelog.md` entry 20)

Below Mach 1, on the base area:

```
level = min( 0.040 / sqrt(C_fB),  0.127 × d_B/d )          Mach ≤ 0.9
C_DB  = level + (0.210 × d_B/d − level) × ((M − 0.9)/0.1)²   0.9 < Mach < 1
```

replacing `min(0.029 / sqrt(C_fB (K − M²)), table(M))`. From Mach 1 nothing changes (Moore & Hymer's table). `C_fB` is still the body's friction only; the boat-tail and hollow-base handling are unchanged.

* **0.040**: mean of the two finned free-flight bodies (Hart C 0.037, Peck A 0.043). Finless bodies (0.049, 0.050) are then under-predicted by about 20 %; stated in the module documentation.
* **Level to Mach 0.9, square-law rise**: Hart's and Peck's curves; the square is an own choice of form that gives a quarter of the rise at Mach 0.95.
* The constant and the shape were fixed from these published base pressures. Disclosed: the constant was scanned (0.029, 0.033, 0.037, 0.040, 0.041, 0.045, 0.050) on the *training* registry and flights, as were a linear rise and a level ending at Mach 0.85 (LOCO 0.2231 and 0.2232, flights 6.40 % / +4.30 % and 6.40 % / +4.29 %; not taken), and three values (0.029, 0.037, 0.041) were looked at against the Hyperion and Prometheus coast logs (holdout flights; a coast Cd, not an apogee) before it was frozen. Training flights alone would have chosen 0.050 (6.23 % / +3.74 %); that was not done. The scorecard's holdout, the seven `.ork` comparisons and the registry holdout were run once, after the freeze.
* Unit tests of the module rewritten for the new law (level to Mach 0.9, quarter rise at 0.95, Hart's four points within 9 %, the cap, Hoerner's eq. 35 for a boat-tail exactly, no step at Mach 1). One app test compares a flight on a seeded drag override with the build-up's; with the larger subsonic base the two differ by 1.2 % of the apogee (0.8 % before). With the exhaust's base credit switched off they differ by 0.06 % (653.22 against 652.84 m; 661.07 m with the credit), so the difference is the credit, which an overridden part cannot take. The test holds 1 % with the credit off and 2 %, one-sided, with it on.
* With it, the 12 `CD0` rows of `agardb-dstg-twt` became reference only (section 2.2). The tables below keep those rows scored in both columns unless they say otherwise, so that "old" against "new" is the model alone.

### 6.2 Registry, leave-one-configuration-out (`scorecard --calibrate`, training only, 19 drag configurations)

| | old | new | (Fleeman base) | (K 0.029 level) | **new, DSTG `CD0` reference only (as stored)** |
|---|---|---|---|---|---|
| points | 652 | 652 | 652 | 652 | 640 |
| CD0 LOCO rms (log) | 0.2247 | **0.2222** | 0.2496 | 0.2206 | 0.2142 |
| `tau` by band (< 0.6, 0.6-0.9, 0.9-1.3, 1.3-2.5) | 0.184, 0.156, 0.244, 0.143 | 0.191, 0.149, 0.242, 0.143 | 0.227, 0.221, 0.250, 0.146 | 0.181, 0.143, 0.241, 0.143 | 0.195, 0.144, 0.230, 0.143 |
| base-drag factor group, ELPD gain (se) / posterior beyond a bound | −224.2 (−1.4) / 42 % | −233.2 (−1.5) / 40 % | −190.1 (−1.0) / 28 % | −185.8 (−1.6) / 90 % | +26.9 (+0.3) / 99 % |
| coverage 68 / 90 % | 0.70 / 0.92 | 0.69 / 0.92 | 0.72 / 0.92 | 0.69 / 0.91 | 0.68 / 0.91 |

No factor is accepted in any column. `crates/bowshock-sim/data/aero-calibration.json` was refitted with the last column (`BOWSHOCK_NEW_CALIBRATION_VERSION=1`, training only; the registry's hashes changed with the DSTG rows; `--calibrate-holdout` was not run on it). The drop from 0.2222 to 0.2142 is the removal of twelve rows the model could not fit, not a better model.

Scorecard points (`CD0` with base; `CA_nobase`, lift and CP rows do not move):

| | n | old: bias, mean error, rms z | new |
|---|---|---|---|
| training, Mach < 0.8 | 22 | +0.013, 11.5 %, 4.90 | +0.025, 12.9 %, 5.01 |
| training, 0.8-1.2 | 287 | +0.011, 16.6 %, 6.32 | +0.008, **15.2 %, 5.97** |
| holdout (once), Mach < 0.8 | 2 | +0.025, 8.2 %, 2.51 | +0.028, 9.1 %, 2.79 |
| holdout (once), 0.8-1.2 | 87 | +0.052, 17.5 %, 7.18 | +0.049, **16.4 %, 6.89** |
| headline CD rms z, training / holdout | | 6.683 / 6.260 | **6.541 / 6.185** |

Holdout free-flight configurations, mean error of CD0 in percent (old → new): `cone-finned-body-rm-l54a27` Mach 0.8-0.95: +27.8 → +24.8, +9.1 → +6.2, +24.3 → +20.4 (three models); `rm10-naca-tn3320` 0.8-0.95: +10.5 → +6.6, 0.95-1.2: −17.4 → −18.4.

### 6.3 Flights, training (20), mean |e| / bias in percent

| | old | new |
|---|---|---|
| all 20 | 6.42 / +4.46 | 6.54 / +4.45 |
| recorded launch weight (6) | 5.58 / −0.25 | 5.77 / −0.53 |
| weighed dry mass, HMC (13) | 7.15 / +7.15 | 7.25 / +7.25 |
| peak Mach < 0.8 (3) | 5.90 / −5.50 | 6.20 / −6.20 |
| 0.8-1.2 (8) | 7.41 / +7.31 | 7.49 / +7.41 |
| ≥ 1.2 (9) | 5.72 / +5.26 | 5.81 / +5.37 |

Unchanged within noise (the mean error is 0.12 point worse, the bias the same). A flight that stays below Mach 0.8 loses 1-2 points of apogee (more base drag at low Mach); a flight that passes Mach 0.9 gains 0.1.

### 6.4 Flights, holdout (22), evaluated once

| | old | new |
|---|---|---|
| all 22 | 10.24 / +8.09 | **9.83 / +7.41** |
| recorded launch weight (15) | 8.74 / +5.62 | 8.45 / +4.93 |
| design-file mass (the seven `.ork`) | 13.47 / +13.38 | 12.79 / +12.73 |
| peak Mach < 0.8 (9) | 9.32 / +8.57 | 8.26 / +7.08 |
| 0.8-1.2 (7) | 9.01 / +7.04 | 9.06 / +6.71 |
| ≥ 1.2 (6) | 13.10 / +8.63 | 13.12 / +8.72 |
| peak speed (4) | 6.62 / +5.77 | 6.63 / +5.83 |

Largest moves: caliber-isp-04 ×3 −1.8 to −2.0 points, UND 2023-04-02 +12.6 → +10.9, UND 2024 full scale +26.7 → +25.3, thunder-and-lightning +13.2 → +11.8, gibb +9.1 → +7.8; Hyperion, Itzamna, Prometheus and every supersonic flight within 0.2.

Monte Carlo intervals against the measured apogees (`scorecard --level3`, 36 flights, 400 runs per variant, with the refitted `tau`; fraction inside the 68 % / 90 % interval, before → after): thrust + mass 0.39 / 0.56 → 0.39 / 0.53; + scalar drag 5 % 0.50 / 0.58 → 0.47 / 0.58; + aerodynamic model form 0.78 / 0.94 → **0.81 / 0.97** (training 0.90 / 1.00 → 0.90 / 1.00, holdout 0.62 / 0.88 → 0.69 / 0.94).

### 6.5 The seven `.ork` flights against OpenRocket and RASAero II (same inputs)

Geometric apogee, Bowshock minus the other program, percent (`flight_comparison table` and `rasaero-ork`, OpenRocket's stored harness outputs, RASAero II from `tools/flight-comparison/rasaero-on-ork.csv`):

| flight | − OpenRocket, old | new | − RASAero II at 30.5 µm, old | new |
|---|---|---|---|---|
| hyperion-ii | +10.2 | +10.3 | +8.1 | +8.0 |
| itzamna-lonestar-2026 | +7.4 | +7.5 | +6.7 | +6.9 |
| und-2023-03-05 | +6.7 | +5.5 | +7.0 | +5.7 |
| und-2023-04-02 | +4.9 | +3.2 | +6.3 | +4.9 |
| und-2024-fullscale | +4.3 | +3.4 | +4.4 | +3.4 |
| und-2024-scale | +0.5 | +0.1 | +3.8 | +3.4 |
| wert-prometheus-2022 | +12.6 | +12.8 | +5.6 | +5.7 |
| **mean** | **+6.7** | **+6.1** | **+6.0** | **+5.4** |

Against the measured apogee (as the altimeter reads): like-for-like 9.3 % / +7.8 % → 9.0 % / +7.3 %; headline 13.5 % / +13.4 % → 12.8 % / +12.7 %; OpenRocket 7.5 % / +1.2 %, RASAero II 8.9 % / +5.2 % (30.5 µm) unchanged.

**The gap to the other programs stays, and on the evidence it should.** It is their base term. The flights that can say whose drag is right are the ones with a recorded launch weight. On the 13 subsonic flights of the RASAero II collection (`docs/flight-comparison.md` §4), the document compares Bowshock and OpenRocket on the altimeter's datum and RASAero II's apogee as published (geometric). Put on the same datum with Bowshock's own conversion factor per flight `[INFERENCE: RASAero II's apogee × Bowshock's as-read / geometric ratio]`:

| 13 flights, peak Mach < 1.2 | mean \|e\| / bias |
|---|---|
| Bowshock, old | 5.4 / +1.2 |
| Bowshock, new | 5.1 / +0.2 |
| OpenRocket | 7.6 / −4.0 |
| RASAero II, as published (geometric against a barometric reading) | 5.4 / +1.3 |
| RASAero II, on the altimeter's datum | 5.7 / −5.5 |

(11 flights below Mach 0.95: Bowshock 4.7 / +0.2 → 4.4 / −0.9; OpenRocket 7.3 / −5.3; RASAero II 5.8 / −5.6.) Where the launch weight is known, both other programs are 4-5.5 % low and Bowshock is unbiased. The seven `.ork` flights, whose flown mass is not known, are the ones where more drag looks better.

### 6.6 Coast-Cd ratios (measured / model, Mach 0.3-0.95)

| | old | new | (Fleeman base) |
|---|---|---|---|
| Adventurer 2022 J530-a (weighed) | 1.004 | 1.003 | 0.87 |
| Adventurer 2022 J825R | 1.005 | 1.001 | 0.87 |
| Adventurer 2022 J530-b | 0.953 | 0.952 | 0.83 |
| Adventurer 2022 J570W | 0.89 | 0.89 | 0.78 |
| Hyperion (fixture mass) | 1.098 | 1.053 | 0.89 |
| Prometheus (sourced mass) | 1.051, slope −0.55 / Mach | 1.015, slope −0.31 / Mach | 0.85 |
| Itzamna (20 µm) | 1.29 | 1.28 | 1.08 |
| E190 | unresolved (0.80-1.26) | | |

## 7. Decision

* **Made (entry 20):** the subsonic base law, level `0.040 / sqrt(C_fB)` to Mach 0.9. It rests on direct base-pressure measurements, improves the registry (LOCO, transonic CD0, both headlines), improves the holdout flights by 0.4 point and leaves the training flights where they were. It is a correction of the base term's Mach shape and level, **not a fix for the flight bias**: 0.7 of the +8.1 points go.
* **Not supported:** any larger base term, a base factor (the calibration rejects one before and after), or the claim that the tunnel registry hides a sting bias in its base evidence.
* **Weakest point:** the constant. Base pressures say 0.037-0.050; free-flight totals of partly laminar models lean toward 0.029; the level for bodies longer than fineness 11 is extrapolated by Hoerner's law. With 0.029 and the new shape the registry is as good (LOCO 0.2206) and the training flights are worse (7.07 % / +5.25 %).
* **The drag deficit on real rockets, as far as the data go** `[INFERENCE]`: there is none on the airframe with a known mass. The `.ork` flights' excess is in quantities these logs cannot separate from drag: flown mass (Cd and boost both scale with it), finish (Hyperion, Itzamna), attitude (Itzamna 38° at burnout, Hyperion's coning) and air brakes.

## 8. Open, and what was not checked

* **The term that was open here, now entry 21 (`docs/research/ork-gap.md` section 4.4): the compressibility rise of the fins' leading-edge pressure drag.** For an airfoil fin it is charged on the section's nose circle since entry 21 (two tunnel reports below Mach 1, one above); for a rounded slab it is unchanged and still open. As written before entry 21: For a rounded or airfoil edge the model takes `(1 − M²)^−0.417 − 1` on the edge area at the Mach number normal to the edge (Niskanen 2009 eq. 3.89; `aero/fin.rs::round_edge_cd`): 0 at Mach 0, 0.13 at 0.5, 0.53 at 0.8, 0.93 at 0.89. On Prometheus it is the fin term's rise of +0.038 in Cd from Mach 0.525 to 0.875 (0.078 → 0.116), half of the model's rise where the measured coast Cd is flat within 1 %; Hyperion's fins have the same section and its ratio also falls with Mach. `[INFERENCE: identified from the code and the two logs, not isolated by a run.]` What would test it: the Arcas fin increments of the registry (Mach 0.6-1.2), a coast log of a rocket with thick rounded fins, and the source of the exponent.
* Not touched: the fin trailing-edge base (`bowshock-reference::blunt_trailing_edge`, already level to Mach 0.9), the Euler/CFD base correlation `bowshock-reference::base_drag`, the jet model (its weak-jet limit reads the unchanged table).
* Other open items, in order of expected yield `[INFERENCE]`: a weighed launch mass for Hyperion and the UND rockets; joint-step and screw-head drag as an optional allowance (2-4 % of Cd), only with a measured coast to check it against; a base pressure measured on a body of fineness 20 or more below Mach 0.9.
* Not verified: the figure readings of Peck (±0.008), Lee & Summers, Tunnell, Cahn, the TP-2638 tables and Hoerner's fig. 37 were made once and not re-read by a second reader; Hart's numbers are the registry's digitisation. Hoerner's individual supports were not traced. The 64 / 36 weighting of Peck's two orifices is Hart's hollow-base weighting borrowed for a flat base (a plain mean gives 0.0435 instead of 0.043). The AGARD and AEDC sting reviews, Faro's report, BRL 653 and Spahr & Dickey were not obtained.

## 9. What reproduces from the repository

| | |
|---|---|
| scorecard, LOCO, level 3 (sections 6.2-6.4) | `scorecard --write-baseline`, `--calibrate`, `--level3` with `BOWSHOCK_RASP_ENG`; the "old" columns need the base law of the commit before entry 20 |
| like-for-like against OpenRocket and RASAero II (6.5) | `SKIP_OPENROCKET=1 tools/flight-comparison/run.sh`, `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref` |
| measured coast Cd of the Adventurer (4.1) | `tools/flight-comparison/coast-logs/hmc_adventurer.py`, `coast_hmc-adventurer-2022-*.csv` |
| measured coast Cd of the `.ork` flights (4.2) | `tools/flight-comparison/coast-logs/` (`README.md`) |
| base pressures with nothing behind the base (3) | `docs/research/aero/base-pressure-no-sting.csv` |
| registry mounting audit (2.1) | `docs/research/aero/registry-mounts.csv` |
| **not kept**: the model's Cd by Mach bin of a fixture's flight (4.1, 4.2, 6.6), the variants "Fleeman base" and "K 0.029 level" (an experiment switch in `base.rs`), the E190 reduction (4.3), the two-term fits, the 13-flight datum conversion of RASAero II (6.5), the excrescence arithmetic (5) | scratch scripts; the numbers of those sections cannot be regenerated from the repository |
