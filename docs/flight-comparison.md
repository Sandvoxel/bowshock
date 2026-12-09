# Like-for-like flight comparison: measured, Bowshock, OpenRocket, RASAero II

State: commit `58229dc` plus uncommitted changes; the numbers below are from that tree. Every table is the output of the script named under it, copied unchanged;
the sentences around the tables cite the table they read. `docs/accuracy.md` is the plain-language summary. Regeneration is in §7.

**What is compared.**

* **Seven `.ork` flights** (`crates/bowshock/assets/validation/flights/ork/`): the measured apogee (a barometric altimeter in every case), OpenRocket 23.09's stored simulation, and Bowshock flying *the same inputs* (the imported `.ork`, its exported thrust curve, rod, site, mean wind, no gusts).
  RASAero II 1.0.2.0 flew them in a Windows VM (`tools/compare-rasaero/vm/`; `tools/flight-comparison/rasaero-on-ork.csv`, §2.2).
* **Twenty-one RASAero II flights** (the `*.json` fixtures of `crates/bowshock/assets/validation/flights/` that carry a RASAero II apogee): the measured apogee, RASAero II's own stored prediction, **OpenRocket flying the same rockets through the `.ork` exporter**, and Bowshock (§3-§4).
* All of these are trend checks. None of the seven `.ork` fixtures records the flown mass, and the RASAero II apogees are its author's published comparisons, not blind predictions.

## 1. Altimeter datum

Every one of the seven measured apogees is a barometric altimeter's pressure altitude, not a geometric height. The scorecard converts a model's geometric apogee to what the altimeter reads in the atmosphere that model flew
(`indicated_above_pad`, `crates/bowshock-sim/tests/scorecard/flights.rs`) before comparing with the measurement. An earlier OpenRocket comparison compared OpenRocket's *geometric* apogee with the measurement. The tables here convert **both** models the same way; the column `OR stored raw` of the error table keeps the unconverted number: OpenRocket 6.2 % mean error / +2.3 % bias unconverted,
7.5 % / +1.2 % converted. The two conventions differ by up to 8.5 points on one flight (Prometheus: −2.5 % raw, −11.0 % converted). The atmosphere used for the conversion takes the flight's site temperature, which for Hyperion, Prometheus and Itzamna is a sun-heated bay sensor; the conversion is then 4-5 % too large against GPS and inertial height, so **the scored errors of those three flights are understated by about 4 points, for all three programs** (against GPS Hyperion was +22.3 % where +17.2 % was scored; `docs/research/flight-bias-cause.md` §4.4). The correction that lowers an error was made (Prometheus's sourced mass); the one that raises errors was not.

## 2. The seven `.ork` flights: measured, Bowshock, OpenRocket, RASAero II

| flight | measured ft (as the altimeter reads) | OpenRocket (stored) | Bowshock like-for-like | Bowshock, scorecard headline | RASAero II, 30.5 µm | RASAero II, 10.2 µm |
|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | +5.4 % | +19.4 % | +21.4 % | +7.2 % | +13.5 % |
| itzamna-lonestar-2026 | 9550 | +1.4 % | +8.9 % | +23.3 % | +12.7 % | +16.9 % |
| und-2023-03-05 | 7182 | -11.1 % | -6.2 % | +1.3 % | -6.1 % | -3.1 % |
| und-2023-04-02 | 5651 | +7.9 % | +11.4 % | +10.9 % | +4.1 % | +6.5 % |
| und-2024-fullscale | 4370 | +14.4 % | +18.3 % | +25.3 % | +19.2 % | +22.4 % |
| und-2024-scale | 740 | +1.7 % | +1.8 % | +10.3 % | +6.1 % | +6.5 % |
| wert-prometheus-2022 | 12780 | -11.0 % | +4.8 % | +3.4 % | -7.1 % | -2.3 % |
| **mean \|e\| / bias** | | 7.5 / +1.2 | 10.1 / +8.3 | 13.7 / +13.7 | 8.9 / +5.2 | 10.2 / +8.6 |

Errors are against the measured apogee as the altimeter reads it (the error table below). "Bowshock like-for-like" flies OpenRocket's inputs: the `.ork`'s own finishes and OpenRocket's exported thrust curve. "Bowshock, scorecard headline" is the flight as the scorecard flies it
(one finish rule: the app's default 20 µm; the catalogue motor at its certified impulse; the flight's logged site; Prometheus at its sourced mass, entry 19). **Bowshock is the furthest of the three programs from the measured apogee on these seven flights**: headline 13.7 % / +13.7 %, like-for-like 10.1 % / +8.3 %, against OpenRocket 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % (30.5 µm; 10.2 % / +8.6 % at 10.2 µm, §2.2). At the same inputs Bowshock flies 7.2 % above OpenRocket on average and 3.4-10.9 % above RASAero II. **§3.5 explains that gap term by term**: OpenRocket has about twice Bowshock's base drag; RASAero II has one and a half to two times its fin drag and about ten times its launch-lug drag (and less base drag); most of the difference is made in the coast. Where a term has been measured the measurement is nearer Bowshock's (free-flight base pressures, plate fins, the coast of the two rockets whose mass is known); thin-fin friction and rail guides are undecided. The other two programs are nearer the measured apogees because all three leave burnout too fast on the flights that have a log and those two then lose more of the excess in the coast [INFERENCE, §3.5]. Unreliable fixtures do not explain the order: the three programs fly the same fixtures at the same masses. **The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for every program** (§1, sun-heated bay temperature). OpenRocket's figure above is the stored simulation, which flies Prometheus at the `.ork`'s 18.47 kg; Bowshock and RASAero II fly the sourced 20.65 kg (§2.2).

### Inputs

Stored simulation of the fixture's `design_sim.note`, flown by OpenRocket 23.09 and by Bowshock with the same conditions. Mass and CG at liftoff, OpenRocket | Bowshock.

| flight | simulation | site altitude m / T K / p kPa (× standard) | rod m, angle | wind m/s | motor curve (OpenRocket's export) | mass kg | CG m | finishes (parts) | import warnings |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | LC M2505 2024-08-29-0900 (ISA) | 295 / 286.2 / 97.87 (×1.000) | 5.18, 0.0° | 2.68 | Cesaroni_Technology_7450M2505-P_ee8f34ee_d0.eng | 22.030 \| 22.030 | 1.690 \| 1.695 | Custom (60 µm) ×6 | 0 |
| itzamna-lonestar-2026 | ITZAMANA ACCURATE (own temperature and pressure) | 393 / 285.4 / 101.93 (×1.054), flown as -50 m | 6.10, 6.0° | 6.71 | AeroTech_M2500T_2a2c010e_d0.eng | 25.424 \| 25.407 | 2.286 \| 2.286 | Rough ×2, Custom (250 µm) ×1, Unfinished ×2 | 5 |
| und-2023-03-05 | L1420-FRR (ISA) | 0 / 288.1 / 101.33 (×1.000) | 3.05, 0.0° | 0.00 | AeroTech_L1420R_1478bdee_dP.eng | 16.926 \| 16.926 | 2.106 \| 2.106 | Custom (60 µm) ×4 | 0 |
| und-2023-04-02 | L1420 (ISA) | 0 / 288.1 / 101.33 (×1.000) | 3.05, 0.0° | 0.00 | AeroTech_L1420R_1478bdee_dP.eng | 19.261 \| 19.261 | 1.456 \| 1.456 | Unfinished ×1, Smooth paint ×3 | 0 |
| und-2024-fullscale | Full-Scale Launch Conditions (3/2/24) (ISA) | 275 / 286.4 / 98.10 (×1.000) | 5.49, 0.0° | 7.60 | AeroTech_L1420R_1478bdee_dP.eng | 20.673 \| 20.670 | 2.449 \| 2.450 | Custom (60 µm) ×4 | 0 |
| und-2024-scale | 5 foot rail, H182R (ISA) | 0 / 288.1 / 101.33 (×1.000) | 1.52, 0.0° | 4.02 | AeroTech_HP-H182R_8614ecb6_d14.eng | 2.806 \| 2.806 | 1.033 \| 1.033 | Custom (60 µm) ×4 | 0 |
| wert-prometheus-2022 | Blue Streak (own temperature and pressure) | 1401 / 306.5 / 86.52 (×1.011), flown as 1313 m | 5.18, 6.0° | 2.00 | Cesaroni_Technology_7579M1520-P_1c80efad_d0.eng | 18.474 \| 18.471 | 1.408 \| 1.408 | Custom (60 µm) ×2 | 0 |

The finishes column is read from the `.ork`s by the importer, which now reads OpenRocket 23.09's finish names correctly. The earlier regeneration of this page read Itzamna's and UND 2023-04-02's parts as "Custom (60 µm)"; they are now Custom (250 µm) on one Itzamna part and "Smooth paint" on three UND 2023-04-02 parts, which moved those two flights' like-for-like numbers before the base law of entry 20 (Itzamna +10.7 → +7.4 %, UND 2023-04-02 −0.5 → +4.9 % above OpenRocket; with entry 20 they are +7.5 and +3.2 %).

### Apogee above the pad, geometric (ft)

OpenRocket stored (with its random gusts) and wind (the same mean wind, no gusts); Bowshock like-for-like (OpenRocket's finishes) and with every finish forced to 60 and 20 um; Bowshock with its own finish table for the same names, which is what the importer gave before it kept OpenRocket's roughness (`finish table`); and the scorecard fixture.

| flight | measured | OR stored | OR wind | BS like-for-like | BS finish table | BS 60 um | BS 20 um | BS fixture |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 9852 | 9853 | 11158 | 11828 | 11158 | 11828 | 12222 |
| itzamna-lonestar-2026 | 9550 | 9577 | 9567 | 10286 | 10286 | 11450 | 12234 | 12038 |
| und-2023-03-05 | 7182 | 6386 | 6386 | 6737 | 7138 | 6737 | 7138 | 7162 |
| und-2023-04-02 | 5651 | 6094 | 6094 | 6291 | 6375 | 6012 | 6288 | 6419 |
| und-2024-fullscale | 4370 | 4996 | 4998 | 5169 | 5410 | 5169 | 5410 | 5347 |
| und-2024-scale | 740 | 752 | 752 | 753 | 766 | 753 | 766 | 782 |
| wert-prometheus-2022 | 12780 | 12461 | 12463 | 14668 | 15443 | 14668 | 15443 | 14536 |

### Error against the measured apogee (%), as the altimeter reads it

Every flight here was measured by a barometric altimeter; each model's geometric apogee is converted in the atmosphere it flew. Last two rows: mean |error| and bias (mean signed error). `OR stored raw` is OpenRocket's geometric apogee against the pressure altitude, the comparison behind the first 6.2 % / +2.3 % figure.

| flight | OR stored | OR wind | BS like-for-like | BS finish table | BS 60 um | BS 20 um | BS fixture | OR stored raw |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +5.4 | +5.4 | +19.4 | +26.5 | +19.4 | +26.5 | +21.4 | +5.3 |
| itzamna-lonestar-2026 | +1.4 | +1.3 | +8.9 | +8.9 | +21.3 | +29.6 | +23.3 | +0.3 |
| und-2023-03-05 | -11.1 | -11.1 | -6.2 | -0.6 | -6.2 | -0.6 | +1.3 | -11.1 |
| und-2023-04-02 | +7.9 | +7.9 | +11.4 | +12.8 | +6.4 | +11.3 | +10.9 | +7.8 |
| und-2024-fullscale | +14.4 | +14.4 | +18.3 | +23.8 | +18.3 | +23.8 | +25.3 | +14.3 |
| und-2024-scale | +1.7 | +1.7 | +1.8 | +3.6 | +1.8 | +3.6 | +10.3 | +1.7 |
| wert-prometheus-2022 | -11.0 | -10.9 | +4.8 | +10.4 | +4.8 | +10.4 | +3.4 | -2.5 |
| **mean \|e\|** | 7.5 | 7.5 | 10.1 | 12.4 | 11.2 | 15.1 | 13.7 | 6.2 |
| **bias** | +1.2 | +1.2 | +8.3 | +12.2 | +9.4 | +14.9 | +13.7 | +2.3 |

* OpenRocket's stored simulations: **7.5 % mean error, +1.2 % bias**. Bowshock on OpenRocket's inputs: **10.1 % / +8.3 %**. The headline Bowshock flight (20 µm everywhere): 13.7 % / +13.7 %; the difference to the like-for-like column is the finish (the `.ork`s' 60 µm against 20 µm), the catalogue motor against OpenRocket's exported curve, the logged site, and Prometheus's mass. The columns "BS finish table", "BS 60 µm" and "BS 20 µm" are the like-for-like flight at other finishes: **20 µm everywhere gives +14.9 % bias, 60 µm everywhere +9.4 %, the `.ork`'s own finishes +8.3 %**, so on these seven flights the rougher skin is nearer the measurements.
* The two finish rules pull the same way and should be read together: the RASAero II setting is not used in the headline because it is "a program setting, not an observation of the rocket", and OpenRocket's own 60 µm is a program default too; flying it lowers the seven-flight bias from +13.7 % to +8.3 %.

### Bowshock against OpenRocket, same inputs (geometric apogee, %)

| flight | like-for-like vs OR wind | like-for-like vs OR stored | 60 um vs OR wind | 20 um vs OR wind | finish table vs OR wind | peak speed, LfL vs OR (%) | peak Mach OR \| BS | measured peak speed m/s |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +13.2 | +13.3 | +13.2 | +20.0 | +20.0 | +3.5 | 0.909 \| 0.941 | 273 |
| itzamna-lonestar-2026 | +7.5 | +7.4 | +19.7 | +27.9 | +7.5 | +2.6 | 0.966 \| 0.991 | 334 |
| und-2023-03-05 | +5.5 | +5.5 | +5.5 | +11.8 | +11.8 | +2.0 | 0.704 \| 0.718 | 272 |
| und-2023-04-02 | +3.2 | +3.2 | -1.3 | +3.2 | +4.6 | +1.3 | 0.625 \| 0.634 | 230 |
| und-2024-fullscale | +3.4 | +3.5 | +3.4 | +8.2 | +8.2 | +1.6 | 0.571 \| 0.581 | 170 |
| und-2024-scale | +0.1 | +0.1 | +0.1 | +1.9 | +1.9 | +0.2 | 0.194 \| 0.194 | 62 |
| wert-prometheus-2022 | +17.7 | +17.7 | +17.7 | +23.9 | +23.9 | +6.4 | 1.007 \| 1.069 | 318 |

Like-for-like Bowshock minus OpenRocket wind: mean +7.2 %, mean |difference| 7.2 %, range +0.1 .. +17.7 %.

Bowshock minus OpenRocket on identical inputs: **mean +7.2 %**, range +0.1 to +17.7 %, peak speed +0.2 to +6.4 %.

### Walk from the scorecard fixture to the like-for-like run (geometric apogee, ft)

Each column changes one input of the one before it: 1 the fixture; 2 OpenRocket's launch conditions (site, rod, wind, atmosphere, latitude), still the fixture's catalogue motor; 3 OpenRocket's exported thrust curve **and** the `.ork`'s own finishes (= like-for-like; the scorecard fixture flies the app's default finish, so this step changes the finish as well as the motor curve). The last column is the like-for-like run with Bowshock's finish table for the same names instead of the `.ork`'s own roughness.

| flight | 1 fixture | 2 + OR conditions | 3 + OR motor curve | OR wind | step 1→2 | 2→3 | remaining vs OR | like-for-like with Bowshock's finish table | its effect |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 12222 | 11953 | 11158 | 9853 | -2.2 | -6.7 | +13.2 | 11828 | +6.0 |
| itzamna-lonestar-2026 | 12038 | 11616 | 10286 | 9567 | -3.5 | -11.5 | +7.5 | 10286 | +0.0 |
| und-2023-03-05 | 7162 | 7111 | 6737 | 6386 | -0.7 | -5.3 | +5.5 | 7138 | +6.0 |
| und-2023-04-02 | 6419 | 6261 | 6291 | 6094 | -2.5 | +0.5 | +3.2 | 6375 | +1.3 |
| und-2024-fullscale | 5347 | 5386 | 5169 | 4998 | +0.7 | -4.0 | +3.4 | 5410 | +4.7 |
| und-2024-scale | 782 | 779 | 753 | 752 | -0.4 | -3.3 | +0.1 | 766 | +1.7 |
| wert-prometheus-2022 | 14536 | 14465 | 14668 | 12463 | -0.5 | +1.4 | +17.7 | 15443 | +5.3 |

Step 1→2 (OpenRocket's launch conditions) is −3.5 to +0.7 %; step 2→3 changes the thrust curve and the finish (header above).

### The flight's own day: OpenRocket and Bowshock in the fixture's site conditions

OpenRocket re-run with the fixture's own altitude, temperature, wind, rod (the scorecard's `launch`, standard pressure at the site; no gusts) against the scorecard's Bowshock run. This is **not** like-for-like: OpenRocket flies the .ork's own finishes and mass; Bowshock flies the scorecard fixture (the app's 20 µm default finish, the sourced 20.65 kg dry mass for Prometheus, the fixture's catalogue motor at its certified impulse) where OpenRocket flies the exported curve. The like-for-like pair is the table above. Apogee as the altimeter reads it.

| flight | measured | OR fixture-day | BS fixture | BS − OR (%) | OR error | BS error | OR peak v m/s | BS peak v m/s |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 9351 | 11357 | +21.5 | -0.0 | +21.4 | 309.1 | 324.8 |
| itzamna-lonestar-2026 | 9550 | 9660 | 11777 | +21.9 | +1.1 | +23.3 | 326.6 | 328.4 |
| und-2023-03-05 | 7182 | 6510 | 7274 | +11.7 | -9.4 | +1.3 | 238.7 | 246.4 |
| und-2023-04-02 | 5651 | 6054 | 6270 | +3.6 | +7.1 | +10.9 | 212.6 | 215.6 |
| und-2024-fullscale | 4370 | 5083 | 5476 | +7.7 | +16.3 | +25.3 | 191.8 | 196.0 |
| und-2024-scale | 740 | 784 | 817 | +4.1 | +6.0 | +10.3 | 65.2 | 66.4 |
| wert-prometheus-2022 | 12780 | 11400 | 13219 | +16.0 | -10.8 | +3.4 | 349.3 | 340.6 |


### 2.1 What the measured apogee and peak speed imply


OpenRocket's thrust curve and finishes, the fixture's site (the scorecard's `launch`), no gusts. `k Cd`: the factor on every drag term that gives the measured apogee (as the altimeter reads it); `m`: the factor on the dry mass that gives it. The peak speed (m/s) each predicts is beside the measured one, which is a GPS ground speed or the altimeter's own velocity (see the fixtures).

| flight | measured apogee ft | BS apogee as read (k = 1, m = 1) | k Cd | peak v at k Cd | m | peak v at m | peak v at k = 1, m = 1 | measured peak v | OR fixture-day peak v |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 10597 | 1.35 | 314 | 1.17 | 283 | 319 | 273 | 309 |
| itzamna-lonestar-2026 | 9550 | 10472 | 1.20 | 329 | 1.18 | 300 | 336 | 334 | 327 |
| und-2023-03-05 | 7182 | 6891 | 0.90 | 246 | 0.93 | 257 | 244 | 272 | 239 |
| und-2023-04-02 | 5651 | 6294 | 1.38 | 213 | 1.11 | 197 | 216 | 230 | 213 |
| und-2024-fullscale | 4370 | 5253 | 1.65 | 187 | 1.19 | 167 | 195 | 170 | 192 |
| und-2024-scale | 740 | 789 | 1.56 | 65 | 1.04 | 63 | 66 | 62 | 65 |
| wert-prometheus-2022 | 12780 | 13419 | 1.12 | 368 | 1.15 | 343 | 372 | 318 | 349 |

`k Cd` is the factor on every Bowshock drag term, and `m` the factor on the dry mass, that would each alone reproduce the measured apogee. Either closes every apogee, so the seven flights cannot say which is wrong. The peak speed separates them only where the logged speed is a measurement of the peak (the four UND speeds are barometer derivatives taken while the barometer lags, so they are reference only, `docs/validation.md`):

* **Hyperion**: the mass hypothesis gives 283 m/s, the drag hypothesis 314, measured 273: *mass is nearer* (the vehicle also has air brakes whose state was not logged, fixture `confidence_reason`).
* **Itzamna**: 300 against 329, measured 334: *drag is nearer*, but that flight tilted 38° at burnout against the model's 13° (entry 19), which neither factor represents.
* **Prometheus**: 343 and 368 against 318: neither; the sourced launch mass (13.93 kg dry, RocketPy's simulation of the flight) takes the scorecard run to +7.1 % in peak speed (entry 19; +6.2 % before entry 21).

### 2.2 RASAero II on the seven `.ork` flights

RASAero II 1.0.2.0 (driven in a Windows VM, `tools/compare-rasaero/vm/`) flew each `.ork` flight as the scorecard flies it: the fixture's site, rail and wind, the launch weight and CG as Bowshock flies them, its own curve of the same motor. RASAero II has eight sand roughnesses, none of them 20 µm: its two nearest finishes, **Rough Camouflage Paint (30.5 µm)** and **Camouflage Paint (10.2 µm)**, bracket Bowshock's 20 µm *roughness* (not its apogee, see below). Numbers are `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, unchanged:

The scorecard's flight of each fixture (its site, rail, wind; launch mass and CG as Bowshock flies them), flown by RASAero II 1.0.2.0 with its own curve of the same motor. Bowshock flies 20 um; RASAero II's two nearest finishes are Rough Camouflage Paint (30.5 um) and Camouflage Paint (10.2 um). OpenRocket is its flight of the fixture's day with the `.ork`'s own finishes and mass. Each geometric apogee is converted to the altimeter's reading in the fixture's atmosphere.

| flight | measured | Bowshock 20 um | OpenRocket | RASAero II 30.5 um | RASAero II 10.2 um | Bowshock error | OpenRocket error | RASAero II error (30.5 um) | (10.2 um) |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 11357 | 9351 | 10029 | 10613 | +21.4 | -0.0 | +7.2 | +13.5 |
| itzamna-lonestar-2026 | 9550 | 11777 | 9660 | 10761 | 11163 | +23.3 | +1.1 | +12.7 | +16.9 |
| und-2023-03-05 | 7182 | 7274 | 6510 | 6741 | 6959 | +1.3 | -9.4 | -6.1 | -3.1 |
| und-2023-04-02 | 5651 | 6270 | 6054 | 5883 | 6018 | +10.9 | +7.1 | +4.1 | +6.5 |
| und-2024-fullscale | 4370 | 5476 | 5083 | 5209 | 5349 | +25.3 | +16.3 | +19.2 | +22.4 |
| und-2024-scale | 740 | 817 | 784 | 785 | 788 | +10.3 | +6.0 | +6.1 | +6.5 |
| wert-prometheus-2022 | 12780 | 13219 | 11400 | 11867 | 12491 | +3.4 | -10.8 | -7.1 | -2.3 |

### The same flights: geometric apogee (ft) and peak speed (ft/s), program against program

`BS at 30.5 um` is Bowshock at the roughness of RASAero II's headline finish, the like-for-like pair. `design` is the `.ork`'s own finish and mass in both (RASAero II's nearest finish to the one covering most of the airframe; the headline's file when that is the same).

| flight | BS 20 um | BS at 30.5 um | RASAero II 30.5 um | BS − RASAero II (%) | RASAero II 10.2 um | BS design | RASAero II design (finish) | peak speed: measured | BS | OpenRocket | RASAero II | BS − RASAero II (%) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 12222 | 11970 | 10793 | +10.9 | 11421 | 11538 | 10793 (Rough Camouflage Paint) | 897 | 1066 | 1014 | 1036 | +2.5 |
| itzamna-lonestar-2026 | 12038 | 11756 | 11000 | +6.9 | 11411 | 10139 | 9945 (Cast Iron (Very Rough)) | 1095 | 1077 | 1071 | 1116 | -3.9 |
| und-2023-03-05 | 7162 | 7014 | 6638 | +5.7 | 6852 | 6761 | 6638 (Rough Camouflage Paint) | 893 | 808 | 783 | 796 | +1.1 |
| und-2023-04-02 | 6419 | 6319 | 6023 | +4.9 | 6162 | 6416 | 6023 (Rough Camouflage Paint) | 755 | 707 | 698 | 699 | +0.9 |
| und-2024-fullscale | 5347 | 5259 | 5086 | +3.4 | 5223 | 5107 | 5086 (Rough Camouflage Paint) | 559 | 643 | 629 | 642 | -0.1 |
| und-2024-scale | 782 | 777 | 752 | +3.4 | 755 | 768 | 752 (Rough Camouflage Paint) | 203 | 218 | 214 | 216 | +0.8 |
| wert-prometheus-2022 | 14536 | 14285 | 13050 | +9.5 | 13735 | 14755 | 13901 (Rough Camouflage Paint) | 1043 | 1117 | 1146 | 1085 | +2.6 |

Apogee, mean |error| / bias over the seven flights (percent, as the altimeter reads): **OpenRocket 7.2 / +1.5**, RASAero II at 30.5 µm 8.9 / +5.2, at 10.2 µm 10.2 / +8.6, Bowshock at 20 µm 13.7 / +13.7 (the OpenRocket figure is its flight of the fixture's day, which differs a little from its stored simulation's 7.5 % / +1.2 %).

* **Apogee: OpenRocket is nearer the measured apogee on average and on Hyperion, Itzamna and UND 2024 full-scale**; Bowshock is nearest on UND 2023-03-05 (+1.3 %) and, against OpenRocket and RASAero II at 30.5 µm, on Prometheus (+3.4 % against −10.8 % and −7.1 %; RASAero II at 10.2 µm reads −2.3 %); RASAero II (30.5 µm) on UND 2023-04-02 (+4.1 %); UND 2024 subscale is a tie (OpenRocket +6.0 %, RASAero II +6.1 %).
* **Peak speed**, where the logged speed is a measurement (Hyperion, Itzamna, Prometheus; the four UND speeds are barometer derivatives and are reference only), error against measured:

| flight | measured ft/s | Bowshock | OpenRocket | RASAero II (30.5 µm) |
|---|---|---|---|---|
| hyperion-ii | 897 | 1066 (+18.8 %) | 1014 (+13.0 %) | 1036 (+15.5 %) |
| itzamna-lonestar-2026 | 1095 | 1077 (-1.6 %) | 1071 (-2.2 %) | 1116 (+1.9 %) |
| wert-prometheus-2022 | 1043 | 1117 (+7.1 %) | 1146 (+9.9 %) | 1085 (+4.0 %) |
| **mean \|e\| / bias** | | 9.2 / +8.1 | 8.4 / +6.9 | 7.1 / +7.1 |

  **RASAero II is nearest on peak speed on average** (7.1 %), then OpenRocket (8.4 %) and Bowshock (9.2 %); per flight OpenRocket is nearest on Hyperion, Bowshock on Itzamna (−1.6 %), RASAero II on Prometheus.
* **Same finish, same flight:** at RASAero II's 30.5 µm Bowshock's apogee is 3.4-10.9 % above RASAero II's on every flight (`BS − RASAero II`), and its peak speed within −3.9 … +2.6 %. RASAero II's smoother finish raises its apogee by 0.4-5.8 % (30.5 → 10.2 µm). The two finishes bracket Bowshock's *roughness*, not its apogee: Bowshock's 20 µm apogee is above RASAero II's at **both** finishes on all seven flights, +4.0 to +13.2 % above the 30.5 µm run and +2.4 to +7.0 % above the 10.2 µm run, which is smoother than Bowshock's.
* **Why Bowshock is above both programs is §3.5.** Mass is the same in all three programs (the design file's; for Prometheus the sourced 20.65 kg in Bowshock and RASAero II, OpenRocket's stored run 18.47 kg), so a wrong flown mass moves them together and cannot make the difference between them. Against RASAero II at the same finish the difference is its fin drag (+5.0 % of apogee on average) and its launch lug (+1.7 %, three flights), its base drag being below Bowshock's (−1.3 %); it is made mostly after burnout (peak speeds agree with RASAero II within −3.9 … +2.6 %). All three read +13 … +19 % above Hyperion's measured peak speed (1066, 1014 and 1036 ft/s against 897): the excess at burnout is shared, and a program with more coast drag loses more of it again [INFERENCE]. No flown mass is recorded for six of the seven; on the two rockets whose mass is known (Prometheus, sourced; the weighed Adventurer, a training flight) the logged coast drag is at or above Bowshock's and below RASAero II's and OpenRocket's (§3.5).
* **Design variants** (the `.ork`'s own finishes and mass, in the second table): RASAero II's nearest finish is Rough Camouflage Paint on six flights and Cast Iron (Very Rough, 254 µm) on Itzamna, whose parts are mostly 500 µm and 150 µm. Bowshock's design apogee is +0.4 … +6.9 % above RASAero II's design apogee on all seven flights (hyperion-ii +6.9, itzamna-lonestar-2026 +2.0, und-2023-03-05 +1.9, und-2023-04-02 +6.5, und-2024-fullscale +0.4, und-2024-scale +2.1, wert-prometheus-2022 +6.1 %, computed from the `BS design` and `RASAero II design` columns); these are program-to-program, not measured.

## 3. Where the Bowshock and OpenRocket apogees differ: the drag-term walk

`flight_comparison decompose` flies Bowshock on a drag table in which one term is OpenRocket's static one and the rest are Bowshock's own, then on OpenRocket's whole static Cd, then with the jet model's base-drag credit switched off (`SimInput::jet_base_drag = false`; the thrust, including its rise with altitude, is unchanged). In that order (percent of OpenRocket's apogee; the sign is Bowshock's excess carried by the term):

Telescoping, in this order, from Bowshock like-for-like to OpenRocket (wind variant): take OpenRocket's base drag; then the rest of its static Cd (friction, pressure, fins, lugs); then remove Bowshock's exhaust-area credit (OpenRocket has none); what is left is not drag (mass, thrust, atmosphere, integration, attitude; Bowshock's rise of thrust with altitude is in it, OpenRocket has none). Percent of OpenRocket's apogee, the sign is Bowshock's excess carried by the term.

| flight | BS − OR (%) | base drag | friction, pressure, fins, lugs | exhaust credit | not drag |
|---|---|---|---|---|---|
| hyperion-ii | +13.2 | +9.4 | +1.9 | +1.4 | +0.6 |
| itzamna-lonestar-2026 | +7.5 | +6.4 | -0.5 | +1.7 | -0.0 |
| und-2023-03-05 | +5.5 | +6.3 | -2.9 | +1.8 | +0.2 |
| und-2023-04-02 | +3.2 | +4.0 | -2.6 | +1.6 | +0.3 |
| und-2024-fullscale | +3.4 | +4.0 | -2.2 | +1.3 | +0.4 |
| und-2024-scale | +0.1 | +1.0 | -1.2 | +0.3 | +0.0 |
| wert-prometheus-2022 | +17.7 | +8.8 | +3.0 | +2.0 | +3.8 |

* **Base drag carries most of the difference: +5.7 % on average (+1.0 to +9.4 %).** OpenRocket (Niskanen eq. 3.94 after Fleeman) takes `0.12 + 0.13 M²` on the base area: 0.132 at Mach 0.3 and 0.225 at 0.9 on Hyperion; Bowshock's law (entry 20: `0.040/√C_fB`, level to Mach 0.9) gives 0.076 and 0.079 (static table below). The measurements do not favour OpenRocket's level (`docs/research/base-drag.md`: free-flight base pressures, the weighed Adventurer coast; §3.5), so this is the term that explains the difference, not the one to change.
* **Friction, pressure, fins and lugs together: −0.6 % on average (−2.9 to +3.0 %).** They cancel inside (§3.5 splits them): OpenRocket's fin friction, at the rocket-length Reynolds number, is below Bowshock's on the chord; its fin leading-edge term, the cylinder rule on the fin's full thickness at the free-stream Mach number, is above Bowshock's, most on the two rockets with airfoil fins (Hyperion, Prometheus), whose leading edge Bowshock charges on the section's nose circle since entry 21. At Mach 0.3 Bowshock's friction + fins + lugs is above OpenRocket's friction on all seven flights (Hyperion 0.357 against 0.319) and its fin term is 1.4-1.6 times OpenRocket's fins (Hyperion 0.079 against 0.054; the last column of the static table is every fin of the sets, where an earlier version of this page read one fin's row as the set and said four to six times). At Mach 0.9 OpenRocket's fins are 0.186 against Bowshock's 0.078 on Hyperion: its pressure term there (0.145 against 0.0025) is that leading-edge term of the three fins (0.140), and it is as large a part of the −37 % total difference as the base term (0.143 against 0.146 of Cd, static table).
* **The exhaust-area credit: +1.4 % on average (+0.3 to +2.0 %)**: the base drag the jet model removes while a motor burns; OpenRocket has none.
* **"Not drag" is small except on Prometheus**: +0.6, −0.0, +0.2, +0.3, +0.4, +0.0, +3.8 %. It is not the mass: both programs fly the same one. It holds everything that is not drag, including **Bowshock's rise of thrust with altitude, which OpenRocket does not have** (entry 13), and the atmosphere (Prometheus, 306.5 K at 1401 m, cools faster in OpenRocket's atmosphere than the standard lapse Bowshock uses; [INFERENCE: not isolated by a run]). The altitude thrust is therefore worth less than a few percent on these flights, but it is **not** separated from the rest by this table.

### 3.1 Apogee carried by each drag term, per flight

**hyperion-ii**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 3401.1 | +0.0 | +13.2 |
| Bowshock, no exhaust credit | 3377.2 | -23.8 | +12.5 |
| OR base drag | 3120.1 | -280.9 | +3.9 |
| OR everything but base (friction, pressure, fins, lugs) | 3315.7 | -85.3 | +10.4 |
| OR whole static Cd | 3064.2 | -336.9 | +2.0 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 3021.1 | -380.0 | +0.6 |
| BS friction ×0.9 | 3486.2 | +85.2 | +16.1 |
| BS pressure ×0.9 | 3398.3 | -2.7 | +13.2 |
| BS base ×0.9 | 3422.1 | +21.0 | +13.9 |
| BS fins ×0.9 | 3424.2 | +23.2 | +14.0 |
| BS lugs ×0.9 | 3399.4 | -1.7 | +13.2 |
| BS every term ×0.9 | 3541.9 | +140.8 | +17.9 |
| BS every finish 20 um | 3605.3 | +204.2 | +20.0 |
| BS every finish 60 um | 3401.1 | +0.0 | +13.2 |

**itzamna-lonestar-2026**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 3135.1 | +0.0 | +7.5 |
| Bowshock, no exhaust credit | 3115.5 | -19.6 | +6.8 |
| OR base drag | 2947.8 | -187.3 | +1.1 |
| OR everything but base (friction, pressure, fins, lugs) | 3149.6 | +14.5 | +8.0 |
| OR whole static Cd | 2963.8 | -171.3 | +1.6 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 2914.5 | -220.6 | -0.0 |
| BS friction ×0.9 | 3243.5 | +108.4 | +11.2 |
| BS pressure ×0.9 | 3144.3 | +9.2 | +7.8 |
| BS base ×0.9 | 3143.1 | +8.0 | +7.8 |
| BS fins ×0.9 | 3158.8 | +23.7 | +8.3 |
| BS lugs ×0.9 | 3134.8 | -0.3 | +7.5 |
| BS every term ×0.9 | 3296.6 | +161.5 | +13.1 |
| BS every finish 20 um | 3728.9 | +593.8 | +27.9 |
| BS every finish 60 um | 3490.0 | +354.9 | +19.7 |

**und-2023-03-05**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 2053.3 | +0.0 | +5.5 |
| Bowshock, no exhaust credit | 2034.0 | -19.3 | +4.5 |
| OR base drag | 1931.5 | -121.9 | -0.8 |
| OR everything but base (friction, pressure, fins, lugs) | 2119.8 | +66.5 | +8.9 |
| OR whole static Cd | 1987.1 | -66.2 | +2.1 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 1951.2 | -102.2 | +0.2 |
| BS friction ×0.9 | 2105.7 | +52.3 | +8.2 |
| BS pressure ×0.9 | 2053.4 | +0.0 | +5.5 |
| BS base ×0.9 | 2066.7 | +13.4 | +6.2 |
| BS fins ×0.9 | 2075.3 | +22.0 | +6.6 |
| BS lugs ×0.9 | 2053.4 | +0.0 | +5.5 |
| BS every term ×0.9 | 2143.8 | +90.5 | +10.1 |
| BS every finish 20 um | 2175.8 | +122.4 | +11.8 |
| BS every finish 60 um | 2053.3 | +0.0 | +5.5 |

**und-2023-04-02**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 1917.5 | +0.0 | +3.2 |
| Bowshock, no exhaust credit | 1897.6 | -19.8 | +2.2 |
| OR base drag | 1843.9 | -73.5 | -0.7 |
| OR everything but base (friction, pressure, fins, lugs) | 1971.4 | +53.9 | +6.1 |
| OR whole static Cd | 1892.0 | -25.5 | +1.9 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 1862.3 | -55.1 | +0.3 |
| BS friction ×0.9 | 1946.2 | +28.7 | +4.8 |
| BS pressure ×0.9 | 1917.4 | -0.0 | +3.2 |
| BS base ×0.9 | 1931.5 | +14.0 | +4.0 |
| BS fins ×0.9 | 1936.2 | +18.7 | +4.2 |
| BS lugs ×0.9 | 1917.4 | -0.0 | +3.2 |
| BS every term ×0.9 | 1980.6 | +63.2 | +6.6 |
| BS every finish 20 um | 1916.6 | -0.8 | +3.2 |
| BS every finish 60 um | 1832.4 | -85.0 | -1.3 |

**und-2024-fullscale**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 1575.6 | +0.0 | +3.4 |
| Bowshock, no exhaust credit | 1565.8 | -9.8 | +2.8 |
| OR base drag | 1515.1 | -60.5 | -0.5 |
| OR everything but base (friction, pressure, fins, lugs) | 1613.7 | +38.1 | +5.9 |
| OR whole static Cd | 1549.1 | -26.5 | +1.7 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 1530.0 | -45.6 | +0.4 |
| BS friction ×0.9 | 1607.3 | +31.7 | +5.5 |
| BS pressure ×0.9 | 1575.6 | +0.0 | +3.4 |
| BS base ×0.9 | 1582.0 | +6.4 | +3.8 |
| BS fins ×0.9 | 1589.8 | +14.2 | +4.4 |
| BS lugs ×0.9 | 1575.6 | +0.0 | +3.4 |
| BS every term ×0.9 | 1629.1 | +53.5 | +6.9 |
| BS every finish 20 um | 1648.9 | +73.3 | +8.2 |
| BS every finish 60 um | 1575.6 | +0.0 | +3.4 |

**und-2024-scale**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 229.6 | +0.0 | +0.1 |
| Bowshock, no exhaust credit | 229.2 | -0.4 | -0.1 |
| OR base drag | 227.3 | -2.3 | -0.9 |
| OR everything but base (friction, pressure, fins, lugs) | 232.4 | +2.9 | +1.4 |
| OR whole static Cd | 230.1 | +0.5 | +0.3 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 229.4 | -0.2 | +0.0 |
| BS friction ×0.9 | 231.2 | +1.6 | +0.8 |
| BS pressure ×0.9 | 229.6 | +0.0 | +0.1 |
| BS base ×0.9 | 229.9 | +0.3 | +0.2 |
| BS fins ×0.9 | 230.4 | +0.8 | +0.5 |
| BS lugs ×0.9 | 229.6 | +0.0 | +0.1 |
| BS every term ×0.9 | 232.3 | +2.8 | +1.3 |
| BS every finish 20 um | 233.6 | +4.0 | +1.9 |
| BS every finish 60 um | 229.6 | +0.0 | +0.1 |

**wert-prometheus-2022**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 4470.9 | +0.0 | +17.7 |
| Bowshock, no exhaust credit | 4433.7 | -37.2 | +16.7 |
| OR base drag | 4135.7 | -335.2 | +8.9 |
| OR everything but base (friction, pressure, fins, lugs) | 4319.5 | -151.4 | +13.7 |
| OR whole static Cd | 4020.8 | -450.1 | +5.8 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 3943.7 | -527.2 | +3.8 |
| BS friction ×0.9 | 4564.4 | +93.5 | +20.2 |
| BS pressure ×0.9 | 4467.9 | -3.0 | +17.6 |
| BS base ×0.9 | 4516.1 | +45.2 | +18.9 |
| BS fins ×0.9 | 4510.8 | +39.9 | +18.7 |
| BS lugs ×0.9 | 4469.0 | -1.9 | +17.6 |
| BS every term ×0.9 | 4667.5 | +196.6 | +22.9 |
| BS every finish 20 um | 4707.1 | +236.2 | +23.9 |
| BS every finish 60 um | 4470.9 | +0.0 | +17.7 |

### 3.2 Static Cd against Mach, Hyperion-II


OpenRocket: its calculator's rocket-level friction (body and fins), pressure and base. Bowshock: friction | pressure | base | fins | lugs, then friction + fins + lugs (the friction-type terms) for the comparison, and the power-on total at the matched exhaust of this site (thrust = the nozzle's ambient pressure force at Mach 2.5 flow).

| Mach | OR total | BS total | Δ | OR friction | BS friction+fins+lugs | Δ | OR pressure | BS pressure | OR base | BS base | Δ | BS power-on total | BS friction \| fins \| lugs | OR fins (every fin of the sets) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.1 | 0.4481 | 0.4353 | -2.9 | 0.3218 | 0.3592 | +11.6 | 0.0050 | 0.0000 | 0.1213 | 0.0761 | -37.2 | 0.3973 | 0.2761 \| 0.0797 \| 0.0034 | 0.0497 |
| 0.3 | 0.4610 | 0.4330 | -6.1 | 0.3193 | 0.3566 | +11.7 | 0.0100 | 0.0000 | 0.1317 | 0.0764 | -42.0 | 0.3948 | 0.2739 \| 0.0793 \| 0.0035 | 0.0544 |
| 0.5 | 0.4890 | 0.4286 | -12.4 | 0.3141 | 0.3516 | +11.9 | 0.0224 | 0.0000 | 0.1525 | 0.0771 | -49.5 | 0.3901 | 0.2695 \| 0.0785 \| 0.0036 | 0.0658 |
| 0.6 | 0.5107 | 0.4257 | -16.6 | 0.3106 | 0.3482 | +12.1 | 0.0333 | 0.0000 | 0.1668 | 0.0775 | -53.5 | 0.3869 | 0.2664 \| 0.0781 \| 0.0037 | 0.0761 |
| 0.7 | 0.5403 | 0.4222 | -21.8 | 0.3064 | 0.3442 | +12.4 | 0.0502 | 0.0000 | 0.1837 | 0.0780 | -57.5 | 0.3832 | 0.2628 \| 0.0776 \| 0.0038 | 0.0923 |
| 0.8 | 0.5841 | 0.4185 | -28.4 | 0.3015 | 0.3398 | +12.7 | 0.0794 | 0.0000 | 0.2032 | 0.0786 | -61.3 | 0.3792 | 0.2587 \| 0.0772 \| 0.0039 | 0.1206 |
| 0.9 | 0.6667 | 0.4181 | -37.3 | 0.2961 | 0.3363 | +13.6 | 0.1453 | 0.0025 | 0.2253 | 0.0794 | -64.8 | 0.3784 | 0.2540 \| 0.0782 \| 0.0041 | 0.1855 |
| 1.0 | 0.6508 | 0.6025 | -7.4 | 0.2803 | 0.3725 | +32.9 | 0.1205 | 0.0200 | 0.2500 | 0.2100 | -16.0 | 0.5296 | 0.2405 \| 0.1277 \| 0.0043 | 0.1580 |
| 1.1 | 0.6947 | 0.6352 | -8.6 | 0.2645 | 0.3745 | +41.6 | 0.2029 | 0.0407 | 0.2273 | 0.2200 | -3.2 | 0.6520 | 0.2269 \| 0.1432 \| 0.0044 | 0.1630 |
| 1.2 | 0.6356 | 0.6189 | -2.6 | 0.2558 | 0.3540 | +38.4 | 0.1714 | 0.0399 | 0.2083 | 0.2250 | +8.0 | 0.6705 | 0.2195 \| 0.1300 \| 0.0045 | 0.1679 |
| 1.5 | 0.5430 | 0.5260 | -3.1 | 0.2293 | 0.3019 | +31.6 | 0.1470 | 0.0367 | 0.1667 | 0.1875 | +12.5 | 0.5690 | 0.1967 \| 0.1005 \| 0.0046 | 0.1770 |
| 2.0 | 0.4707 | 0.4254 | -9.6 | 0.1873 | 0.2445 | +30.5 | 0.1584 | 0.0359 | 0.1250 | 0.1450 | +16.0 | 0.4333 | 0.1607 \| 0.0790 \| 0.0048 | 0.1823 |
| 3.0 | 0.3735 | 0.2894 | -22.5 | 0.1230 | 0.1658 | +34.8 | 0.1672 | 0.0337 | 0.0833 | 0.0900 | +8.0 | 0.2783 | 0.1055 \| 0.0554 \| 0.0049 | 0.1814 |

The other six flights are in `<workdir>/decompose.md`. The base columns cross at Mach 1.0-1.2: Bowshock's base term is 37-65 % below OpenRocket's from Mach 0.1 to 0.9 on Hyperion and 8-16 % above it from Mach 1.2 to 2 (the Aeroprediction mean curve against Fleeman's `0.25/M`).

### 3.3 What the flight logs say about the coast Cd

The coast-phase Cd the flight logs imply, `D/m = −dV/dt − g sin γ` after burnout, `Cd_eff = 2 m (D/m) / (ρ V² A_ref)` with OpenRocket's burnout mass and reference area (the flown mass is unknown: **±5 % systematic**), by Mach bin
(`tools/flight-comparison/coast-logs/coast_<id>.csv` and `.md`, with the method, the raw-log URLs and the noise; the OpenRocket and Bowshock columns are the coast means of `decompose.md`, bins of 0.05 averaged in pairs; bins below Mach 0.2 are not resolved and are not shown; the UND flights are noise-limited and not shown):

| flight | Mach | measured Cd_eff | OpenRocket | Bowshock | measured / OR | measured / BS |
|---|---|---|---|---|---|---|
| Hyperion-II | 0.2-0.3 | 0.390 | 0.457 | 0.433 | 0.85 | 0.90 |
| Hyperion-II | 0.4-0.5 | 0.393 | 0.481 | 0.430 | 0.82 | 0.91 |
| Hyperion-II | 0.6-0.7 | 0.404 | 0.524 | 0.424 | 0.77 | 0.95 |
| Prometheus | 0.2-0.3 | 0.362 | 0.409 | 0.395 | 0.89 | 0.92 |
| Prometheus | 0.4-0.5 | 0.311 | 0.434 | 0.392 | 0.71 | 0.79 |
| Prometheus | 0.6-0.7 | 0.312 | 0.481 | 0.387 | 0.65 | 0.81 |
| Prometheus | 0.8-0.9 | 0.315 | 0.581 | 0.381 | 0.54 | 0.83 |
| Itzamna | 0.2-0.3 | 0.416 | 0.585 | 0.565 | 0.71 | 0.74 |
| Itzamna | 0.4-0.5 | 0.473 | 0.601 | 0.562 | 0.79 | 0.84 |
| Itzamna | 0.6-0.7 | 0.485 | 0.625 | 0.560 | 0.78 | 0.87 |
| Itzamna | 0.8-0.9 | 0.524 | 0.668 | 0.556 | 0.78 | 0.94 |

* **Which Bowshock this is.** The Bowshock column is the like-for-like flight at the `.ork`'s own finishes (60 µm on most parts), at OpenRocket's burnout mass, not the 20 µm headline of §2. Against the **headline model at the fixture's mass** the measured coast `CdA/m` was 1.10 on Hyperion, 1.28 on Itzamna and 0.83 on Prometheus (0.95 at its sourced mass) before entry 20, and 1.05, 1.28 and 1.02 with its base law (`docs/research/flight-bias-cause.md` §4, `docs/research/base-drag.md` §4.2); by bin, with entry 21, it is 1.06-1.11 on Hyperion, 1.04-1.08 on Prometheus above Mach 0.4 and 1.20-1.24 on Itzamna (§3.5). Itzamna's is the 20 µm default on a rocket whose file says 150-500 µm: 0.75-0.93 at the file's finishes.
* **Level:** at OpenRocket's burnout mass the measured coast Cd is below both programs on these three flights (Bowshock's: 5-10 % below on Hyperion, 8-21 % on Prometheus, 6-26 % on Itzamna, from the table). Cd scales with the flown mass, which no flight records. This page argues for 13-21 % more mass than the files on several of these rockets (§2.1; Prometheus's sourced mass is 12 % above OpenRocket's 18.47 kg): with it the measured values rise by that factor, to about 1.0-1.15 of Bowshock's on Hyperion, and the table says nothing against Bowshock's drag. The bin-to-bin scatter of the measured Cd is 5-10 % (`coast_hyperion-ii.md`), so single bins are not firm.
* **Mach dependence:** from Mach 0.2-0.3 to 0.6-0.7 OpenRocket's coast Cd rises +15 % (Hyperion), +18 % (Prometheus) and +7 % (Itzamna); Bowshock's changes by −2 %, −2 % and −1 %; the measured one by +4 %, −14 % and +17 %. Hyperion's is level, as Bowshock's is; Prometheus's is level from Mach 0.4 to 0.9 (0.311-0.315, its lowest bin apart), as Bowshock's is (0.392 to 0.381) and OpenRocket's is not (0.434 to 0.581); Itzamna's rise (GPS ground speed in a 6.7 m/s wind) is beyond OpenRocket's.
* So the logs do **not** show that Bowshock's coast drag is too low: against the headline model the measured drag is 1-2 % high on the weighed airframe, 6-11 % high on Hyperion at the file's mass, 4-8 % high on Prometheus at its sourced mass above Mach 0.4, and high on Itzamna at 20 µm; where the mass is known it is further below RASAero II's and OpenRocket's than it is above Bowshock's (§3.5). They do not choose between the base-drag laws of the programs on level; the weighed airframe and the free-flight base pressures do (`docs/research/base-drag.md`).

### 3.4 Where the +8.3 % is made

The flights with a flight log were split into boost and coast (`docs/aero-changelog.md` entry 19; the per-flight table is in `docs/research/flight-bias-cause.md`). **That split is weak and not reproducible from the repository** (scratch scripts). Over the 21 flights with a log, at commit `5384615`: total +8.8 % = **+10.9 % made before burnout** and **−1.9 % in the coast**; the seven holdout flights +13.3 % = +17.8 % − 3.9 %. On the **six rows with unadjusted inertial data** (four 2022 Adventurer flights, Hyperion, Prometheus) it is **+8.8 / −1.4**; eight rows use an accelerometer closed with a fitted offset (±5 % in impulse per unit mass), four are UND barometer rows (the least reliable), and on 9 of the 18 rows with both numbers the coast part and the measured coast drag disagree in sign. The measured burnout speed is 8-26 % below Bowshock's on the rockets whose flown mass is unrecorded or doubtful (1-5 % on the one airframe that was weighed).
What this supports: the boost is short of impulse per unit mass on most logged flights (mass or delivered impulse; one flight has a sourced mass, Prometheus), the obsolete J570W file (not an `.ork` flight, fixed in entry 19) and trajectories the scorecard does not fly (Itzamna's 38° tilt at burnout). What it does **not** decide is the drag: a mass error is shared by all three programs and cannot make the difference between them. That difference is §3.5.

### 3.5 The gap to OpenRocket and to RASAero II, term by term

`flight_comparison gap` puts each drag term of the other program into Bowshock's table in turn and flies it (`<workdir>/gap.md` has all seven flights with their Cd by term at Mach 0.3 to 0.9). OpenRocket's terms are its calculator's per-component forces (a component's row is one instance, one fin of a fin set: the harness writes the count). RASAero II writes no drag by component, so its terms are differences of its Aero Plots tables of each rocket as flown, without the lug, with 0.1 mm fins, without fins, and with a nozzle exit as wide as the base, whose power-off less power-on Cd is its base drag (`tools/flight-comparison/rasaero-aero.csv`, exported in the VM; its rules were inferred from those outputs, its code was not read). OpenRocket is compared with Bowshock at the `.ork`'s finishes (the like-for-like flight), RASAero II with Bowshock at 30.5 µm on the scorecard's flight. The evidence for each term, its sources and its limits are in `docs/research/ork-gap.md`.

**Static Cd by term, mean of the seven rockets** (alpha 0, sea level; means of the per-flight tables of `gap.md`):

| Mach | program | body (friction and pressure) | base | fins | lugs | total |
|---|---|---|---|---|---|---|
| 0.3 | OpenRocket | 0.285 | 0.125 | 0.079 | 0.003 | 0.493 |
| 0.3 | Bowshock, the file's finishes | 0.288 | 0.073 | 0.113 | 0.002 | 0.476 |
| 0.3 | RASAero II, 30.5 µm | 0.253 | 0.052 | 0.193 | 0.017 | 0.516 |
| 0.3 | Bowshock, 30.5 µm | 0.246 | 0.077 | 0.101 | 0.002 | 0.425 |
| 0.3 | Bowshock, 20 µm (headline) | 0.226 | 0.080 | 0.095 | 0.002 | 0.403 |
| 0.5 | OpenRocket | 0.280 | 0.145 | 0.085 | 0.003 | 0.513 |
| 0.5 | Bowshock, the file's finishes | 0.283 | 0.074 | 0.112 | 0.002 | 0.471 |
| 0.5 | RASAero II, 30.5 µm | 0.252 | 0.052 | 0.151 | 0.017 | 0.472 |
| 0.5 | Bowshock, 30.5 µm | 0.243 | 0.077 | 0.100 | 0.002 | 0.422 |
| 0.5 | Bowshock, 20 µm (headline) | 0.223 | 0.081 | 0.094 | 0.002 | 0.400 |
| 0.7 | OpenRocket | 0.273 | 0.175 | 0.096 | 0.004 | 0.547 |
| 0.7 | Bowshock, the file's finishes | 0.276 | 0.075 | 0.111 | 0.002 | 0.464 |
| 0.7 | RASAero II, 30.5 µm | 0.237 | 0.065 | 0.144 | 0.017 | 0.464 |
| 0.7 | Bowshock, 30.5 µm | 0.238 | 0.078 | 0.099 | 0.002 | 0.417 |
| 0.7 | Bowshock, 20 µm (headline) | 0.219 | 0.082 | 0.093 | 0.002 | 0.396 |
| 0.9 | OpenRocket | 0.265 | 0.215 | 0.130 | 0.004 | 0.613 |
| 0.9 | Bowshock, the file's finishes | 0.272 | 0.076 | 0.110 | 0.002 | 0.460 |
| 0.9 | RASAero II, 30.5 µm | 0.215 | 0.086 | 0.151 | 0.017 | 0.469 |
| 0.9 | Bowshock, 30.5 µm | 0.235 | 0.080 | 0.098 | 0.002 | 0.415 |
| 0.9 | Bowshock, 20 µm (headline) | 0.217 | 0.083 | 0.093 | 0.002 | 0.395 |

**The apogee each term carries** (`gap.md`, unchanged):

| flight | BS − OR | base | body pressure | fin edges | fin friction | body friction | lugs | not the static Cd (exhaust credit, thrust, atmosphere) | BS − RASAero II | lugs | fins | base | body (friction and pressure) | not the static Cd |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +13.2 | +9.3 | +0.0 | +4.4 | -2.3 | -0.3 | +0.0 | +2.0 | +10.9 | +2.7 | +7.3 | -1.2 | +0.3 | +1.7 |
| itzamna-lonestar-2026 | +7.5 | +6.4 | +0.0 | +1.4 | -2.6 | -0.3 | +1.0 | +1.7 | +6.9 | +6.0 | +5.5 | +0.2 | -2.8 | -2.1 |
| und-2023-03-05 | +5.5 | +6.3 | +0.1 | +0.2 | -2.8 | -0.4 | +0.0 | +2.1 | +5.7 | +0.0 | +5.0 | -2.2 | +1.2 | +1.7 |
| und-2023-04-02 | +3.2 | +4.0 | +0.0 | +0.2 | -2.5 | -0.2 | +0.0 | +1.8 | +4.9 | +0.0 | +4.4 | -2.2 | +1.1 | +1.6 |
| und-2024-fullscale | +3.4 | +4.0 | +0.0 | +0.1 | -2.2 | -0.2 | +0.0 | +1.7 | +3.4 | +0.0 | +2.6 | -1.3 | +1.0 | +1.1 |
| und-2024-scale | +0.1 | +1.0 | +0.0 | -0.0 | -1.1 | -0.1 | +0.0 | +0.3 | +3.4 | +0.0 | +3.0 | -0.4 | +0.1 | +0.6 |
| wert-prometheus-2022 | +17.7 | +8.7 | +0.1 | +5.7 | -2.4 | -0.3 | +0.0 | +5.9 | +9.5 | +2.8 | +7.5 | -1.7 | +0.6 | +0.3 |
| **mean** | +7.2 | +5.7 | +0.0 | +1.7 | -2.3 | -0.3 | +0.1 | +2.2 | +6.4 | +1.7 | +5.0 | -1.3 | +0.2 | +0.7 |

* **Against OpenRocket (+7.2 % on average) the gap is its base drag (+5.7 %).** Its fins cancel inside: its fin friction, taken at the rocket-length Reynolds number, is 35-43 % below Bowshock's on the chord (−2.3 %), and its leading-edge term, the cylinder rule on the fin's full thickness at the free-stream Mach number, is above Bowshock's (+1.7 %; +4.4 and +5.7 % on Hyperion and Prometheus, whose airfoil leading edge Bowshock charges on the section's nose circle since entry 21). "Not the static Cd" (+2.2 %) is Bowshock's exhaust credit, its rise of thrust with altitude and the atmosphere.
* **Against RASAero II at the same finish (+6.4 %) the gap is its fin drag (+5.0 %) and its launch lug (+1.7 %: Hyperion +2.7, Itzamna +6.0, Prometheus +2.8, the three files that model their rail guides as a lug), while its base drag is *below* Bowshock's (−1.3 %).** Bowshock flown on RASAero II's whole static table lands within −2.2 to +1.7 % of RASAero II's own apogee, so the static table is the difference.
* **The two other programs agree with each other on apogee and on no single term**: their base terms differ by a factor of 2.4-2.8 and their fin terms by 1.2-2.4 (Mach 0.3-0.9, the mean table).
* **Most of it is made in the coast**: the drag work of the differences along Bowshock's flight is 57-80 % after burnout against OpenRocket and 66-81 % against RASAero II (the `drag work` column of `gap.md`).

**Each term against measured data.** `flight_comparison gap-data` (`<workdir>/gap-data.md`, unchanged) runs both programs on three training geometries with measured drag:

#### Hart, NACA RM L52E06: free-flight total CD0, finless and with four square-edged fins (training)

Fin increment = fins on less fins off, on the body's frontal area. Bowshock at the flight's Reynolds number, RASAero II at sea level with its Polished finish; its fin section is `Square` as the registry's (`Rounded` beside it: the fins have a rounded leading edge and a square trailing edge).

| Mach | measured finless | finned | increment | Bowshock finless | finned | increment | RASAero II finless | finned | increment (Square) | increment (Rounded) | increment (0.1 mm fins) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.70 | 0.230 | 0.334 | 0.104 | 0.228 | 0.361 | 0.133 | 0.199 | 0.438 | 0.239 | 0.111 | 0.006 |
| 0.75 | 0.225 | 0.334 | 0.108 | 0.227 | 0.359 | 0.133 | 0.198 | 0.426 | 0.228 | 0.106 | 0.006 |
| 0.80 | 0.227 | 0.334 | 0.107 | 0.226 | 0.358 | 0.133 | 0.197 | 0.413 | 0.215 | 0.102 | 0.006 |
| 0.85 | 0.230 | 0.336 | 0.106 | 0.228 | 0.360 | 0.132 | 0.197 | 0.399 | 0.202 | 0.097 | 0.005 |
| 0.90 | 0.231 | 0.347 | 0.116 | 0.231 | 0.363 | 0.132 | 0.196 | 0.387 | 0.191 | 0.093 | 0.005 |

Base drag of that body on its base area: Mach 0.7: Bowshock 0.125, RASAero II 0.068; Mach 0.8: Bowshock 0.127, RASAero II 0.079; Mach 0.9: Bowshock 0.127, RASAero II 0.090; Mach 0.95: Bowshock 0.148, RASAero II 0.107.

#### Arcas half-scale tunnel models, NASA TN D-4013: axial force without the base, fins off and on (training)

Four double-wedge fins. RASAero II at sea level, Polished, the fins at the end of the tube (it has none on a boat-tail); its base drag is the same with and without fins, so the increment needs no base correction.

| model | Mach | measured fins off | on | increment | Bowshock off | on | increment | RASAero II increment |
|---|---|---|---|---|---|---|---|---|
| short | 0.6 | 0.222 | 0.300 | 0.078 | 0.222 | 0.279 | 0.058 | 0.106 |
| short | 0.8 | 0.233 | 0.332 | 0.099 | 0.223 | 0.279 | 0.056 | 0.112 |
| short | 0.9 | 0.264 | 0.420 | 0.156 | 0.234 | 0.289 | 0.055 | 0.115 |
| long | 0.6 | 0.250 | 0.347 | 0.097 | 0.273 | 0.331 | 0.058 | 0.106 |
| long | 0.8 | 0.253 | 0.371 | 0.118 | 0.273 | 0.330 | 0.056 | 0.112 |
| long | 0.9 | 0.272 | 0.453 | 0.181 | 0.284 | 0.339 | 0.055 | 0.115 |

#### HMC Madcow Adventurer, the weighed airframe: coast Cd of two straight flights of June 2022 (training)

Measured: `coast-logs/coast_hmc-adventurer-2022-*.csv` (axial accelerometer, the weighed mass). Bowshock: the scorecard's flight of the fixture (20 um), its Cd in the same Mach bins. RASAero II: its sea-level table at the middle of the bin, the same airframe at five of its finishes (roughness in um); at the flight's Reynolds number its friction is a few percent higher.

| flight | Mach | measured | Bowshock 20 um | RASAero II 0 | 1.3 | 6.4 | 10.2 | 30.5 | measured / Bowshock | / RASAero II 0 | / 6.4 | / 10.2 | / 30.5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| j530-a | 0.3-0.4 | 0.556 | 0.551 | 0.568 | 0.568 | 0.568 | 0.574 | 0.644 | 1.01 | 0.98 | 0.98 | 0.97 | 0.86 |
| j530-a | 0.4-0.5 | 0.541 | 0.547 | 0.541 | 0.541 | 0.541 | 0.559 | 0.628 | 0.99 | 1.00 | 1.00 | 0.97 | 0.86 |
| j530-a | 0.5-0.6 | 0.539 | 0.543 | 0.516 | 0.516 | 0.519 | 0.543 | 0.612 | 0.99 | 1.04 | 1.04 | 0.99 | 0.88 |
| j530-a | 0.6-0.7 | 0.534 | 0.538 | 0.495 | 0.495 | 0.503 | 0.527 | 0.596 | 0.99 | 1.08 | 1.06 | 1.01 | 0.90 |
| j530-a | 0.7-0.8 | 0.530 | 0.532 | 0.474 | 0.474 | 0.488 | 0.512 | 0.581 | 1.00 | 1.12 | 1.09 | 1.04 | 0.91 |
| j530-a | 0.8-0.9 | 0.527 | 0.526 | 0.463 | 0.463 | 0.482 | 0.506 | 0.574 | 1.00 | 1.14 | 1.09 | 1.04 | 0.92 |
| j825r | 0.3-0.4 | 0.539 | 0.551 | 0.568 | 0.568 | 0.568 | 0.574 | 0.644 | 0.98 | 0.95 | 0.95 | 0.94 | 0.84 |
| j825r | 0.4-0.5 | 0.542 | 0.547 | 0.541 | 0.541 | 0.541 | 0.559 | 0.628 | 0.99 | 1.00 | 1.00 | 0.97 | 0.86 |
| j825r | 0.5-0.6 | 0.538 | 0.543 | 0.516 | 0.516 | 0.519 | 0.543 | 0.612 | 0.99 | 1.04 | 1.04 | 0.99 | 0.88 |
| j825r | 0.6-0.7 | 0.537 | 0.538 | 0.495 | 0.495 | 0.503 | 0.527 | 0.596 | 1.00 | 1.09 | 1.07 | 1.02 | 0.90 |
| j825r | 0.7-0.8 | 0.539 | 0.532 | 0.474 | 0.474 | 0.488 | 0.512 | 0.581 | 1.01 | 1.14 | 1.10 | 1.05 | 0.93 |
| j825r | 0.8-0.9 | 0.542 | 0.526 | 0.463 | 0.463 | 0.482 | 0.506 | 0.574 | 1.03 | 1.17 | 1.13 | 1.07 | 0.95 |

RASAero II's Adventurer by term at Mach 0.5 (bare body \| fins of 0.1 mm \| fins): zero roughness 0.347 \| 0.008 \| 0.181; 10.2 um 0.369 \| 0.008 \| 0.181; 30.5 um 0.439 \| 0.008 \| 0.181; its base drag 0.036.
Bowshock's at Mach 0.5, sea level, 20 um: body 0.359, base 0.036, fins 0.150 (friction 0.133).

| what the other program has more of | apogee it carries | which side the measurements favour |
|---|---|---|
| OpenRocket: base drag `0.12 + 0.13 M²` | +5.7 % | **Bowshock**: free-flight base pressures of finned bodies (Hart, Peck: OpenRocket's law is 33-82 % above them at Mach 0.7-0.9, Bowshock within 10 %; `docs/research/base-drag.md` §3); the weighed Adventurer; Prometheus's coast at its sourced mass (measured over OpenRocket's 0.54-0.82; −8.8 % of apogee from the logged state, below); the level Mach shape of Hyperion and Prometheus; RASAero II's own base term is lower than Bowshock's |
| OpenRocket: the fins' leading edge as a cylinder of the fin's whole thickness | +1.7 % | **Bowshock** for airfoil fins: two tunnel reports (Graham, ARC R&M 3465; Wilby, ARC CP 921) measure a rise 3-10 times smaller even on the nose circle below Mach 1, and a third (Heitmeyer, NACA RM A54A04, in the registry) a sixth to a twentieth of the full-thickness cylinder at Mach 1.3-1.9 (`docs/aero-changelog.md` entry 21). Not measured for a plate with rounded edges, where the two programs differ only in the Mach number they take |
| OpenRocket: *less* fin friction (one coefficient at the rocket's length) | −2.3 % | **undecided**: Hart's fin increment is 14-28 % below Bowshock's, the Arcas increments are above it |
| RASAero II: square and rounded fins charged by the frontal area of their edges (five flights) | +2.6 to +5.5 % | **Bowshock** against its `Square` (65-130 % above Hart's free-flight fin increment, Bowshock 14-28 % above it); the weighed Adventurer (rounded fins) reads 5-16 % below RASAero II at 30.5 µm |
| RASAero II: airfoil and wedge fins at about twice flat-plate friction (Hyperion, Prometheus) | +7.3, +7.5 % | **undecided**: the Arcas tunnel increments are nearer RASAero II (+36 to −5 % below Mach 0.9; Bowshock −26 to −53 %), Prometheus's coast at its sourced mass is nearer Bowshock (measured over RASAero II's 0.80-0.92, over Bowshock's 1.04-1.15) |
| RASAero II: a launch lug at 5.7 times its frontal disc (three flights) | +2.7 to +6.0 % | **none measured**: a blunt cylinder in axial flow is 0.8-1.0 on its frontal area (Hoerner), a third of it; Bowshock charges 0.34. The real rail guides are probably between the two programs [INFERENCE] |
| RASAero II: *less* base drag (0.055-0.09 on the base area) | −1.3 % | **Bowshock**: RASAero II is 26-51 % below the free-flight base pressures |

**The coast against the logs.** Measured coast deceleration by drag over each model's at the same speed and density (`gap.md`; bins of 0.1 of Mach; Prometheus: RASAero II and Bowshock at 30.5 and 20 µm fly the sourced mass, OpenRocket and "file finishes" the `.ork`'s):

| flight | Mach | measured Cd_eff | / OpenRocket | / Bowshock, file finishes | / RASAero II 30.5 µm | / Bowshock 30.5 µm | / Bowshock 20 µm |
|---|---|---|---|---|---|---|---|
| Hyperion-II | 0.3-0.4 | 0.401 | 0.86 | 0.93 | 0.86 | 1.02 | 1.08 |
| Hyperion-II | 0.4-0.5 | 0.393 | 0.82 | 0.91 | 0.84 | 1.00 | 1.06 |
| Hyperion-II | 0.5-0.6 | 0.407 | 0.81 | 0.95 | 0.87 | 1.05 | 1.10 |
| Hyperion-II | 0.6-0.7 | 0.404 | 0.77 | 0.95 | 0.85 | 1.05 | 1.10 |
| Hyperion-II | 0.7-0.8 | 0.402 | 0.72 | 0.96 | 0.84 | 1.05 | 1.11 |
| Prometheus | 0.3-0.4 | 0.342 | 0.82 | 0.87 | 0.92 | 1.09 | 1.15 |
| Prometheus | 0.4-0.5 | 0.311 | 0.72 | 0.79 | 0.83 | 0.99 | 1.04 |
| Prometheus | 0.5-0.6 | 0.316 | 0.70 | 0.81 | 0.84 | 1.02 | 1.07 |
| Prometheus | 0.6-0.7 | 0.312 | 0.65 | 0.81 | 0.82 | 1.01 | 1.06 |
| Prometheus | 0.7-0.8 | 0.311 | 0.60 | 0.81 | 0.81 | 1.01 | 1.06 |
| Prometheus | 0.8-0.9 | 0.315 | 0.54 | 0.83 | 0.80 | 1.03 | 1.08 |
| Itzamna | 0.3-0.4 | 0.458 | 0.77 | 0.81 | 0.85 | 1.13 | 1.20 |
| Itzamna | 0.4-0.5 | 0.473 | 0.79 | 0.84 | 0.91 | 1.17 | 1.24 |
| Itzamna | 0.5-0.6 | 0.470 | 0.77 | 0.84 | 0.94 | 1.16 | 1.23 |

Each program's coast flown from the **logged** state half a second after burnout, so that the boost is out of it (`coast-logs/coast_from_state.md`, written by `coast_from_state.py`, unchanged):

#### Hyperion-II

Blue Raven inertial velocity and height. State at 3.5 s: 589 m above the pad, 260.8 m/s, 88.0 deg above the horizon; logged apogee 2912 m (9554 ft).

| drag used for the coast | mass kg | apogee m | against the logged apogee | Cd factor that reaches it |
|---|---|---|---|---|
| OpenRocket (file finishes) | 18.61 | 2744 | -5.8 % | 0.79 |
| RASAero II 30.5 um | 18.61 | 2796 | -4.0 % | 0.85 |
| RASAero II 10.2 um | 18.61 | 2898 | -0.5 % | 0.98 |
| Bowshock file finishes | 18.61 | 2868 | -1.5 % | 0.94 |
| Bowshock 30.5 um | 18.61 | 2934 | +0.8 % | 1.03 |
| Bowshock 20 um (headline) | 18.61 | 2972 | +2.1 % | 1.09 |
| no drag | | 4053 | +39.2 % | |

Every program's drag at one mass, apogee against the logged one:

| mass after burnout | OpenRocket (file finishes) | RASAero II 30.5 um | RASAero II 10.2 um | Bowshock file finishes | Bowshock 30.5 um | Bowshock 20 um (headline) |
|---|---|---|---|---|---|---|
| 18.61 kg (the scorecard's) | -5.8 % | -4.0 % | -0.5 % | -1.5 % | +0.8 % | +2.1 % |
| 21.77 kg (+17 %) | -1.9 % | -0.1 % | +3.2 % | +2.3 % | +4.4 % | +5.7 % |
| 22.51 kg (+21 %) | -1.1 % | +0.7 % | +4.0 % | +3.1 % | +5.2 % | +6.4 % |

Bowshock's own flight (the .ork finishes and mass) at 3.5 s: 657 m, 302.2 m/s (+15.9 % against the log).
Bowshock's own flight (headline) at 3.5 s: 665 m, 311.7 m/s (+19.5 % against the log).

#### Prometheus

TeleMetrum vertical speed; the start height is the barometric apogee less the integral of that speed; flight path 6 deg off the vertical (the rail). State at 5.4 s: 1156 m above the pad, 305.6 m/s, 84.0 deg above the horizon; logged apogee 4280 m (14042 ft).

| drag used for the coast | mass kg | apogee m | against the logged apogee | Cd factor that reaches it |
|---|---|---|---|---|
| OpenRocket (file finishes) | 14.74 | 3764 | -12.1 % | 0.59 |
| RASAero II 30.5 um | 16.91 | 4022 | -6.0 % | 0.77 |
| RASAero II 10.2 um | 16.91 | 4159 | -2.8 % | 0.88 |
| Bowshock file finishes | 14.73 | 4012 | -6.3 % | 0.77 |
| Bowshock 30.5 um | 16.91 | 4236 | -1.0 % | 0.96 |
| Bowshock 20 um (headline) | 16.91 | 4283 | +0.1 % | 1.00 |
| no drag | | 5872 | +37.2 % | |

Every program's drag at one mass, apogee against the logged one:

| mass after burnout | OpenRocket (file finishes) | RASAero II 30.5 um | RASAero II 10.2 um | Bowshock file finishes | Bowshock 30.5 um | Bowshock 20 um (headline) |
|---|---|---|---|---|---|---|
| 16.91 kg (the scorecard's) | -8.8 % | -6.0 % | -2.8 % | -3.0 % | -1.0 % | +0.1 % |

Bowshock's own flight (the .ork finishes and mass) at 5.4 s: 1195 m, 343.4 m/s (+12.4 % against the log).
Bowshock's own flight (headline) at 5.4 s: 1062 m, 325.5 m/s (+6.5 % against the log).

* **Prometheus is the one `.ork` flight with a sourced mass, and its log sides with Bowshock**: the measured coast drag is 1.04-1.08 of the headline model's above Mach 0.4 (1.15 in the lowest bin), 0.80-0.92 of RASAero II's and 0.54-0.82 of OpenRocket's; from the logged state at that mass Bowshock's drag reaches the logged apogee within +0.1 %, RASAero II's ends −6.0 % low (−2.8 % at 10.2 µm) and OpenRocket's −8.8 %.
* **The weighed Adventurer** (training) agrees with Bowshock in level and Mach shape (0.98-1.03) and reads 5-16 % below RASAero II at the finish used for the seven flights (0.84-0.95; 0.94-1.07 at 10.2 µm).
* **Hyperion cannot rank the programs on level**: the coast measures `CdA/m`, its mass is unknown and it carries air brakes whose state was not logged. Bowshock's coast fits at the file's mass (+2.1 %), RASAero II's if the rocket flew 17 % heavy (−0.1 %). Whatever it weighed, from the file's mass to 21 % more, Bowshock's coast from the logged state ends +2.1 to +6.4 % high, of a scored error of +21.4 %. Its level Mach shape is against OpenRocket's rise (ratio 0.86 falling to 0.72).
* **Itzamna** decides nothing: its file says 150-500 µm and its log is a GPS speed at 23-75° of tilt. The UND logs are noise.
* **Why the other two programs are nearer these apogees: a cancellation** [INFERENCE from the two logs with unadjusted inertial data]. Half a second after burnout the headline model is 19.5 % (Hyperion) and 6.5 % (Prometheus) faster than the log, and the three programs leave burnout at nearly the same speed (Hyperion: measured 897 ft/s; OpenRocket 1014, RASAero II 1036, Bowshock 1066; Bowshock against RASAero II −3.9 … +2.6 % over the seven). The two programs with more coast drag then lose more of that shared excess and land nearer the measured apogee. On the evidence above their extra drag is not there, so the agreement is two errors that offset, and the open question on these flights is the boost (mass or delivered impulse, §3.4), not a drag term.
* **Undecided, with the measurement that would settle each**: the friction-like level of thin sharp or airfoil fins on a body (fins-on less fins-off axial force of a second small-fin configuration on a cylinder, chord Reynolds number 1e6-3e6, Mach 0.3-0.9); rail guides and lugs, 0.5-6 % of apogee between the programs (a rail button and a lug on a plate in a turbulent boundary layer, or two coasts of one weighed rocket with buttons and with fly-away guides); the leading edge of a plate with semicircular edges at Mach 0.5-1 (its section drag at `t/c` 2-5 %); the real section of the WERT fins (a drawing with the nose radius); Hyperion's and the UND rockets' level (the weighed launch mass, Hyperion's air-brake log).

## 4. The twenty-one RASAero II flights: measured, RASAero II, OpenRocket, Bowshock

OpenRocket flew each fixture as an `.ork` written by the Bowshock exporter (`tools/flight-comparison/openrocket-on-rasaero.sh`): the airframe, one fin set, two rail buttons, the document's whole dry mass as one component (so OpenRocket's launch mass and CG are the fixture's), the motor curve Bowshock flies (as a RASP file), and one stored simulation at the fixture's site with no gusts, flown by OpenRocket 23.09 at its own 50 ms step.
Not carried to OpenRocket (it has no such input): the nose tip radius, the nozzle exit diameter, and a hexagonal fin section (written as an airfoil); finishes are written as the nearest of OpenRocket's nine. All 21 loaded without warnings and mass, CG and the motor impulse match the fixtures (CSV columns `launch_mass_kg_*`, `cg_m_*`); OpenRocket tumbled on one flight.

| fixture | peak Mach BS \| OR | measured ft | RASAero II ft | OpenRocket ft | Bowshock ft | RASAero II error | OpenRocket error | Bowshock error | OR − RASAero | BS − RASAero |
|---|---|---|---|---|---|---|---|---|---|---|
| blister | 0.85 \| 0.83 | 9026 | 8347 | 8618 | 8964 | -7.5 % | -9.7 % | -6.1 % | +3.2 % | +7.4 % |
| byrum | 0.72 \| 0.71 | 5732 | 5280 | 5860 | 6107 | -7.9 % | -7.0 % | -3.1 % | +11.0 % | +15.7 % |
| caliber-isp-04-team-1 | 0.67 \| 0.66 | 3837 | 3943 | 3889 | 4038 | +2.8 % | -3.7 % | -0.1 % | -1.4 % | +2.4 % |
| caliber-isp-04-team-2 | 0.65 \| 0.63 | 3710 | 3871 | 3820 | 3952 | +4.3 % | -1.8 % | +1.6 % | -1.3 % | +2.1 % |
| caliber-isp-04-team-3 | 0.64 \| 0.63 | 3964 | 3871 | 3819 | 3951 | -2.3 % | -8.3 % | -5.2 % | -1.4 % | +2.1 % |
| caliber-isp-05-columbia | 0.88 \| 0.84 | 5085 | 4842 | 4779 | 5115 | -4.8 % | -8.3 % | -1.9 % | -1.3 % | +5.6 % |
| caliber-isp-05-discovery | 0.84 \| 0.81 | 4930 | 4831 | 4770 | 5074 | -2.0 % | -6.0 % | -0.0 % | -1.3 % | +5.0 % |
| cancer-descending | 0.58 \| 0.57 | 6188 | 6328 | 6507 | 6772 | +2.3 % | -4.3 % | -0.4 % | +2.8 % | +7.0 % |
| dont-debate-this | 3.10 \| 3.03 | 56573 | 62308 | 58661 | 63628 | +10.1 % | -3.4 % | +4.7 % | -5.9 % | +2.1 % |
| gibb | 0.56 \| 0.55 | 3913 | 4310 | 4413 | 4635 | +10.1 % | +2.6 % | +7.8 % | +2.4 % | +7.5 % |
| ion-drive | 0.76 \| 0.74 | 8027 | 8642 | 7212 | 7493 | +7.7 % | -18.3 % | -15.1 % | -16.5 % | -13.3 % |
| rabia-short-fin-can | 0.90 \| 0.87 | 10584 | 10376 | 10499 | 11339 | -2.0 % | -7.7 % | -0.3 % | +1.2 % | +9.3 % |
| raven | 1.08 \| 1.07 | 8815 | 9288 | 10751 | 11017 | +5.4 % | +11.0 % | +13.7 % | +15.8 % | +18.6 % |
| thunder-and-lightning | 0.56 \| 0.55 | 3577 | 3989 | 4307 | 4398 | +11.5 % | +9.5 % | +11.8 % | +8.0 % | +10.2 % |
| torrent | 1.27 \| 1.25 | 12807 | 13852 | 14011 | 15021 | +8.2 % | +3.5 % | +11.0 % | +1.1 % | +8.4 % |
| fmj-balls-005 | 2.29 \| 2.32 | 37981 | 38820 | 42217 | 36837 | +2.2 % | +11.2 % | -3.0 % | +8.8 % | -5.1 % |
| fmj-black-rock-6 | 2.45 \| 2.47 | 30038 | 32646 | 31205 | 30818 | +8.7 % | +3.9 % | +2.6 % | -4.4 % | -5.6 % |
| kinsel-a601 | 2.08 \| 2.35 | 42771 | 41086 | 61082 | 45946 | -3.9 % | +42.8 % | +7.4 % | +48.7 % | +11.8 % |
| kline-rogers-l500 | 1.83 \| 1.99 | 24771 | 26485 | 24264 | 22247 | +6.9 % | -2.0 % | -10.2 % | -8.4 % | -16.0 % |
| proteus-6 (tumbled) | 2.96 \| 2.68 | 85067 | 86799 | 12122 | 106720 | +2.0 % | -85.8 % | +25.5 % | -86.0 % | +23.0 % |
| qu8k | 3.61 \| 3.48 | 121478 | 116254 | 127078 | 157882 | -4.3 % | +4.6 % | +30.0 % | +9.3 % | +35.8 % |

(errors against the measured apogee: Bowshock and OpenRocket as the altimeter reads it, RASAero II as published; "OR − RASAero" and "BS − RASAero" compare geometric apogees. Source: `tools/flight-comparison/openrocket-on-rasaero.csv`.)

* **Proteus 6**: OpenRocket tumbled mid-burn at about Mach 2.3 (large angle of attack); its 12 122 ft is not a flight of the rocket and is left out of every aggregate below.
* **Kinsel A-601**: mass, CG, motor impulse and stability match the fixture and OpenRocket does not tumble; its supersonic drag is lower (peak Mach 2.35 against Bowshock 2.08); fin section square instead of airfoil moves OpenRocket's apogee only from 18618 to 16977 m, Bowshock is 13993 m: the aerodynamic models differ, not the export

Mean |error| / bias, percent (computed from the CSV):

| set | n | RASAero II vs measured | OpenRocket vs measured | Bowshock vs measured | OpenRocket vs RASAero II | Bowshock vs RASAero II |
|---|---|---|---|---|---|---|
| 20 flights (Proteus 6 excluded) | 20 | 5.7 / +2.3 | 8.5 / +0.4 | 6.8 / +2.3 | 7.7 / +3.5 | 9.6 / +5.5 |
| 13 flights, peak Mach < 1.2 | 13 | 5.4 / +1.4 | 7.6 / -4.0 | 5.2 / +0.2 | 5.2 / +1.6 | 8.2 / +6.1 |
| 7 flights, peak Mach ≥ 1.2 (Proteus 6 excluded) | 7 | 6.3 / +4.0 | 10.2 / +8.7 | 9.8 / +6.1 | 12.4 / +7.0 | 12.1 / +4.5 |
| 6 of those without Kinsel A-601 | 6 | 6.7 / +5.3 | 4.8 / +3.0 | 10.2 / +5.9 | 6.3 / +0.1 | 12.2 / +3.3 |

Reading it, plainly:

* **Against the measurements RASAero II is nearest overall** (20 flights: 5.7 % / +2.3 %), Bowshock next (6.8 % / +2.3 %), OpenRocket last on mean error (8.5 % / +0.4 %).
* **Below Mach 1.2 (13 flights, all with a recorded launch weight) Bowshock and RASAero II are about level on mean error** (5.2 % and 5.4 %); OpenRocket is 7.6 % and 4.0 % *low* on average. RASAero II's published apogees are geometric; put on the altimeter's datum with Bowshock's own conversion factor per flight it is 5.7 % / −5.5 % [INFERENCE: the conversion is Bowshock's, not RASAero II's]. So where the launch weight is known OpenRocket and RASAero II both read 4-5.5 % low and Bowshock is unbiased (5.2 % / +0.2 % here; `docs/research/base-drag.md` §6.5 has 5.1 % / +0.2 % with the datum computed there). On those flights OpenRocket and RASAero II are close to each other (mean difference 5.2 %, OpenRocket +1.6 % above), and Bowshock is above both (mean +6.1 % above RASAero II).
* **Supersonic is where the programs part**: on six supersonic flights without Kinsel OpenRocket (4.8 % / +3.0 %) is nearer the measurements than RASAero II (6.7 % / +5.3 %) and Bowshock (10.2 % / +5.9 %); with Kinsel OpenRocket is 10.2 % because it reads +42.8 % on that flight (peak Mach 2.35 against Bowshock's 2.08). Qu8k: OpenRocket +4.6 %, RASAero II −4.3 %, Bowshock +30.0 %.
* Excluding Proteus 6, against RASAero II OpenRocket is **+3.5 % / 7.7 %** and Bowshock **+5.5 % / 9.6 %**.

### RASAero II fixtures: measured, RASAero II, Bowshock

Geometric apogee above the pad (ft; RASAero II's prediction is read as a geometric height, as the fixtures' README does). Bowshock flies the app's default finish (20 um) at the fixture's site and the same motor curve as RASAero II; `as read` is Bowshock's apogee as the altimeter of the flight reads it, the number the scorecard scores against `measured`. The last columns are the speeds: RASAero II's own simulated maximum (the example files) and Bowshock's.

| fixture | peak Mach (BS) | measured | RASAero II | BS geometric | BS as read | BS − RASAero (%) | RASAero error vs measured | BS error vs measured | RASAero peak ft/s | BS peak ft/s | Δ | fin edges / A_ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| blister | 0.85 | 9026 | 8347 | 8964 | 8479 | +7.4 | -7.5 | -6.1 | 950 | 960 | +1.1 | 0.352 |
| byrum | 0.72 | 5732 | 5280 | 6107 | 5556 | +15.7 | -7.9 | -3.1 | – | 834 | – | 0.338 |
| caliber-isp-04-team-1 | 0.67 | 3837 | 3943 | 4038 | 3835 | +2.4 | +2.8 | -0.1 | 755 | 763 | +1.1 | 0.232 |
| caliber-isp-04-team-2 | 0.65 | 3710 | 3871 | 3952 | 3768 | +2.1 | +4.3 | +1.6 | 725 | 731 | +0.9 | 0.232 |
| caliber-isp-04-team-3 | 0.64 | 3964 | 3871 | 3951 | 3759 | +2.1 | -2.3 | -5.2 | 723 | 729 | +0.8 | 0.232 |
| caliber-isp-05-columbia | 0.88 | 5085 | 4842 | 5115 | 4989 | +5.6 | -4.8 | -1.9 | 952 | 982 | +3.1 | 0.232 |
| caliber-isp-05-discovery | 0.84 | 4930 | 4831 | 5074 | 4930 | +5.0 | -2.0 | -0.0 | 913 | 937 | +2.6 | 0.232 |
| cancer-descending | 0.58 | 6188 | 6328 | 6772 | 6161 | +7.0 | +2.3 | -0.4 | – | 667 | – | 0.358 |
| dont-debate-this | 3.10 | 56573 | 62308 | 63628 | 59235 | +2.1 | +10.1 | +4.7 | – | 3454 | – | 0.168 |
| gibb | 0.56 | 3913 | 4310 | 4635 | 4217 | +7.5 | +10.1 | +7.8 | 638 | 651 | +2.0 | 0.197 |
| ion-drive | 0.76 | 8027 | 8642 | 7493 | 6817 | -13.3 | +7.7 | -15.1 | – | 873 | – | 0.097 |
| rabia-short-fin-can | 0.90 | 10584 | 10376 | 11339 | 10554 | +9.3 | -2.0 | -0.3 | – | 1021 | – | 0.299 |
| raven | 1.08 | 8815 | 9288 | 11017 | 10024 | +18.6 | +5.4 | +13.7 | 1243 | 1249 | +0.5 | 0.370 |
| thunder-and-lightning | 0.56 | 3577 | 3989 | 4398 | 4000 | +10.2 | +11.5 | +11.8 | 632 | 644 | +1.9 | 0.099 |
| torrent | 1.27 | 12807 | 13852 | 15021 | 14211 | +8.4 | +8.2 | +11.0 | – | 1433 | – | 0.149 |
| fmj-balls-005 | 2.29 | 37981 | 38820 | 36837 | 36837 | -5.1 | +2.2 | -3.0 | 2566 | 2582 | +0.6 | 0.116 |
| fmj-black-rock-6 | 2.45 | 30038 | 32646 | 30818 | 30818 | -5.6 | +8.7 | +2.6 | 2744 | 2761 | +0.6 | 0.116 |
| kinsel-a601 | 2.08 | 42771 | 41086 | 45946 | 45946 | +11.8 | -3.9 | +7.4 | 2089 | 2250 | +7.7 | 0.211 |
| kline-rogers-l500 | 1.83 | 24771 | 26485 | 22247 | 22247 | -16.0 | +6.9 | -10.2 | 2229 | 2049 | -8.1 | 0.467 |
| proteus-6 | 2.96 | 85067 | 86799 | 106720 | 106720 | +23.0 | +2.0 | +25.5 | 3063 | 3215 | +5.0 | 0.179 |
| qu8k | 3.61 | 121478 | 116254 | 157882 | 157882 | +35.8 | -4.3 | +30.0 | 3753 | 3893 | +3.7 | 0.136 |

21 flights: Bowshock − RASAero II (geometric) mean +6.4 %, mean |difference| 10.2 %, 17 of them beyond ±5 %. Against the measurement: RASAero II mean |error| 5.6 % (bias +2.3 %), Bowshock 7.7 % (bias +3.4 %).

On the 11 flights with a peak Mach below 0.9 the correlation of the Bowshock − RASAero II gap with the fin-edge area over the reference area is r = +0.53.

(This is `flight_comparison rasaero`, Bowshock against RASAero II without OpenRocket; the CSV above has the OpenRocket column.)

### Flights beyond ±5 % of RASAero II: the apogee each Bowshock drag term carries

Bowshock's own drag terms are scaled on a drag table (all Mach numbers); the apogee change of 10 % less of one term is the share of the flight's loss that term carries. `k` is the factor on that term (alone) that gives RASAero II's apogee, or the whole Cd for `all` (and `no credit` the apogee without the exhaust-area credit on the base drag, whose factor on the other terms is not searched). A factor outside 0.3-1.7 is `–`: no plausible change of that term alone reaches it.

| fixture | peak Mach | BS − RASAero | no credit | friction −10 % | pressure −10 % | base −10 % | fins −10 % | lugs −10 % | all −10 % | k friction | k pressure | k base | k fins | k all | k all to the measured (as read) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| blister | 0.85 | +7.4 | -0.3 | +2.3 | +0.0 | +0.4 | +1.2 | +0.3 | +4.3 | 1.34 | – | – | 1.66 | 1.18 | 0.85 |
| byrum | 0.72 | +15.7 | -0.7 | +2.8 | -0.0 | +0.5 | +1.6 | +0.2 | +5.3 | 1.61 | – | – | – | 1.33 | 0.94 |
| caliber-isp-05-columbia | 0.88 | +5.6 | -1.4 | +3.5 | +0.0 | +1.0 | +1.3 | +0.4 | +6.6 | 1.17 | – | 1.57 | 1.43 | 1.09 | 0.97 |
| caliber-isp-05-discovery | 0.84 | +5.0 | -1.3 | +3.4 | -0.0 | +1.0 | +1.3 | +0.4 | +6.4 | 1.15 | – | 1.52 | 1.40 | 1.09 | 1.00 |
| cancer-descending | 0.58 | +7.0 | -1.0 | +1.3 | -0.0 | +0.5 | +0.9 | +0.1 | +2.8 | 1.56 | – | – | – | 1.26 | 0.98 |
| gibb | 0.56 | +7.5 | -0.8 | +2.5 | -0.0 | +0.5 | +1.0 | -0.0 | +4.1 | 1.32 | – | – | – | 1.20 | 1.20 |
| ion-drive | 0.76 | -13.3 | -0.4 | +2.5 | +1.2 | +0.2 | +0.7 | +0.2 | +5.0 | 0.47 | – | – | – | 0.73 | 0.69 |
| rabia-short-fin-can | 0.90 | +9.3 | -0.8 | +2.6 | +0.1 | +0.5 | +0.9 | +0.3 | +4.5 | 1.37 | – | – | – | 1.22 | 0.99 |
| raven | 1.08 | +18.6 | -0.5 | +3.3 | -0.0 | +0.5 | +1.0 | +0.6 | +5.8 | 1.59 | – | – | – | 1.35 | 1.26 |
| thunder-and-lightning | 0.56 | +10.2 | -0.8 | +2.5 | -0.0 | +0.5 | +0.8 | +0.4 | +4.3 | 1.44 | – | – | – | 1.26 | 1.30 |
| torrent | 1.27 | +8.4 | +0.2 | +2.5 | +0.2 | +1.2 | +1.0 | +0.2 | +5.5 | 1.34 | – | – | – | 1.16 | 1.22 |
| fmj-balls-005 | 2.29 | -5.1 | -1.7 | +2.3 | +1.1 | +1.4 | +1.2 | -0.2 | +7.1 | 0.79 | 0.58 | 0.66 | 0.64 | 0.92 | 0.95 |
| fmj-black-rock-6 | 2.45 | -5.6 | -1.5 | +1.9 | +2.9 | +1.1 | +1.0 | -0.1 | +7.7 | 0.72 | 0.81 | 0.52 | 0.50 | 0.92 | 1.03 |
| kinsel-a601 | 2.08 | +11.8 | +0.8 | +1.8 | +0.6 | +1.7 | +3.4 | +0.3 | +8.6 | 1.66 | – | – | 1.40 | 1.16 | 1.10 |
| kline-rogers-l500 | 1.83 | -16.0 | +1.7 | +3.1 | +0.4 | +1.9 | +3.1 | -0.0 | +9.3 | 0.48 | – | – | 0.49 | 0.81 | 0.88 |
| proteus-6 | 2.96 | +23.0 | -5.3 | +2.8 | +1.5 | +0.7 | +1.0 | +1.3 | +7.7 | – | – | – | – | 1.28 | 1.31 |
| qu8k | 3.61 | +35.8 | -5.7 | +2.3 | +2.2 | +0.8 | +1.8 | +1.0 | +8.4 | – | – | – | – | 1.37 | 1.32 |

### The same flights: where Bowshock's drag energy goes, and the boost

Energy the flight spends against drag over the ascent (`cd_term q A_ref v dt`) by term, burning | coasting, as a percentage of the ascent's total; `burn` is the share of the total spent while the motor burns. Peak speed (ft/s): Bowshock's, Bowshock with the whole Cd scaled by the factor that gives RASAero II's apogee (`k apogee`, the table above), RASAero II's stored one, and `k peak`, the whole-Cd factor that gives RASAero II's peak speed where it is stored.

| fixture | burn | friction | pressure | base | fins | lugs | BS peak | BS peak at k apogee | RASAero II peak | k peak |
|---|---|---|---|---|---|---|---|---|---|---|
| blister | 17 % | 9 \| 45 | 0 \| 0 | 1 \| 9 | 5 \| 23 | 1 \| 5 | 960 | 952 | 950 | 1.25 |
| byrum | 33 % | 18 \| 36 | 0 \| 0 | 2 \| 7 | 11 \| 22 | 2 \| 3 | 834 | 810 | – | – |
| caliber-isp-05-columbia | 35 % | 20 \| 35 | 0 \| 0 | 4 \| 12 | 8 \| 14 | 3 \| 4 | 982 | 969 | 952 | 1.23 |
| caliber-isp-05-discovery | 32 % | 19 \| 37 | 0 \| 0 | 3 \| 13 | 7 \| 14 | 2 \| 4 | 937 | 927 | 913 | 1.21 |
| cancer-descending | 37 % | 18 \| 29 | 0 \| 0 | 4 \| 12 | 13 \| 21 | 1 \| 2 | 667 | 657 | – | – |
| gibb | 30 % | 19 \| 42 | 0 \| 0 | 3 \| 11 | 8 \| 18 | 0 \| 0 | 651 | 643 | 638 | 1.32 |
| ion-drive | 44 % | 22 \| 29 | 12 \| 14 | 1 \| 3 | 7 \| 9 | 2 \| 2 | 873 | 899 | – | – |
| rabia-short-fin-can | 33 % | 20 \| 39 | 1 \| 1 | 2 \| 8 | 7 \| 14 | 3 \| 5 | 1021 | 1002 | – | – |
| raven | 33 % | 17 \| 39 | 0 \| 0 | 5 \| 7 | 7 \| 13 | 4 \| 7 | 1249 | 1212 | 1243 | 1.05 |
| thunder-and-lightning | 32 % | 19 \| 39 | 0 \| 0 | 2 \| 10 | 7 \| 13 | 3 \| 7 | 644 | 633 | 632 | 1.27 |
| torrent | 31 % | 12 \| 31 | 2 \| 4 | 10 \| 17 | 6 \| 13 | 2 \| 3 | 1433 | 1411 | – | – |
| fmj-balls-005 | 9 % | 4 \| 31 | 2 \| 17 | 0 \| 22 | 3 \| 20 | 0 \| 0 | 2582 | 2587 | 2566 | 1.11 |
| fmj-black-rock-6 | 14 % | 4 \| 21 | 7 \| 36 | 0 \| 15 | 3 \| 14 | 0 \| 0 | 2761 | 2773 | 2744 | 1.07 |
| kinsel-a601 | 60 % | 13 \| 9 | 5 \| 3 | 13 \| 9 | 26 \| 17 | 2 \| 2 | 2250 | 2126 | 2089 | 1.21 |
| kline-rogers-l500 | 77 % | 23 \| 9 | 5 \| 1 | 19 \| 5 | 29 \| 8 | 0 \| 0 | 2049 | 2206 | 2229 | 0.79 |
| proteus-6 | 41 % | 17 \| 23 | 9 \| 11 | 1 \| 9 | 6 \| 8 | 8 \| 9 | 3215 | 3103 | 3063 | 1.39 |
| qu8k | 46 % | 15 \| 16 | 13 \| 13 | 2 \| 8 | 11 \| 11 | 6 \| 6 | 3893 | 3719 | 3753 | 1.30 |

Where a peak speed is stored for RASAero II (12 of the flights above), the factor on every Bowshock drag term that reproduces its apogee reproduces its peak speed to −2.5 … +1.8 % (`BS peak at k apogee` against `RASAero II peak`), but the whole-Cd factor that gives RASAero II's *peak speed* (`k peak`) differs from `k all` by −0.30 … +0.19 (Raven 1.05 against 1.35; the two FMJ flights 1.11 and 1.07 against 0.92): the peak speed is insensitive to the factor, so this is **not** evidence that RASAero II's drag is a uniform multiple of Bowshock's.

## 5. Caveats

* The seven `.ork` flights are bracket checks (`low` or `medium` confidence; none records the flown mass: Hyperion's payload ballast is "subject to change", Prometheus' `.ork` is "not as flown", the UND revisions are unrecorded).
* OpenRocket 23.09's results come from the harness (`tools/openrocket-harness`): the seven-flight side is `<workdir>/ref`, re-run unless `SKIP_OPENROCKET=1`. Its stored simulations fly gusts and move by up to 0.2 % from run to run on these files (about 1 % on staged rockets, `docs/openrocket-comparison.md`).
* RASAero II's drag by term (§3.5) is differences of its sea-level Aero Plots tables, and its rules are inferred from those outputs; the limits of the measured comparisons are in `docs/research/ork-gap.md` §7.
* RASAero II was not re-run for the 21-flight tables of §4: those numbers are its stored outputs (apogees and speeds of its example files and its comparison page). The seven `.ork` flights of §2.2 were flown in RASAero II 1.0.2.0 in a Windows VM.
* Three RASAero II fixtures were not flown: `ezi-65-j450st` (no motor J450) and `rabia` (no motor L1080) are missing from the local `rasp.eng`; `hmc-e190-h148r` is not a RASAero II fixture and its launch mass is unknown (17-22 % above the stated one by the accelerometer integral, `docs/aero-changelog.md` entry 19). `docs/validation.md` still lists the third with the RASP reason.
* Six of the 21 flights are "local": their motor curves exist only in RASAero II's own `rasp.eng` (not redistributable); they reproduce only with `BOWSHOCK_RASP_ENG`. (`docs/validation.md` and `run.sh` speak of "Mach 1.8-3.3" for them; Qu8k reaches Mach 3.6.)

## 6. What would complete this page

* The weighed launch mass of Hyperion and of the UND flights, and Hyperion's air-brake log, which would decide mass against drag (§2.1).
* The measurements of the last bullet of §3.5 (thin-fin friction, rail guides, the leading edge of a rounded plate, the WERT fin section).

## 7. How to regenerate this document

```sh
# Bowshock, OpenRocket (harness, headless), the RASAero II fixtures, the RASAero II runs of the seven .ork flights; WRITE_DOCS=1 also rewrites this page
WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the same, reusing the OpenRocket output in <workdir>/ref
SKIP_OPENROCKET=1 WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the 21 RASAero II fixtures flown in OpenRocket through the .ork exporter -> tools/flight-comparison/openrocket-on-rasaero.csv (needs the OpenRocket jar and java)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/openrocket-on-rasaero.sh
# the coasts from the logged state of §3.5 -> coast-logs/coast_from_state.md (the raw logs: coast-logs/fetch-logs.sh <dir>)
(cd tools/flight-comparison/coast-logs && LFL_LOGS=<dir> LFL_REF=<workdir>/ref GAP_DUMP=<workdir>/dump python3 coast_from_state.py > coast_from_state.md)
```

`run.sh` writes `table.md` (§2), `implied.md` (§2.1), `decompose.md` (§3), `rasaero.md` (§4), `rasaero-ork.md` (§2.2; `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, the CSV being RASAero II's own, from the VM run), and `gap.md` and `gap-data.md` (§3.5; RASAero II's terms from `tools/flight-comparison/rasaero-aero.csv`, its Aero Plots tables exported in the VM: `tools/compare-rasaero/vm/README.md`), and `tools/flight-comparison/make_flight_comparison.py <workdir>` assembles this page from them. Every table is copied from those files, the CSV or `coast-logs/`; the mean and range lines under the tables, the three-way tables of §2 and §4, the grouped statistics of §4, the mean table of §3.5 and the means and ranges quoted beside the tables of §2 and §3 are computed by the script. The other sentences quote numbers typed into the script: after a regeneration that moves them, read the prose beside each table (`git diff docs/flight-comparison.md` shows what moved).
