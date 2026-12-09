# Like-for-like flight comparison: measured, Bowshock, OpenRocket, RASAero II

State: commit `27344c6` plus the uncommitted working tree of 2026-12-09 (the `.ork` importer and exporter, the base law of `docs/aero-changelog.md` entry 20, `flight_comparison.rs`, `compare_rasaero.rs`); the numbers below are from that tree. Every table is the output of the script named under it, copied unchanged;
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
| hyperion-ii | 9353 | +5.4 % | +16.3 % | +18.2 % | +7.2 % | +13.5 % |
| itzamna-lonestar-2026 | 9550 | +1.2 % | +8.9 % | +23.3 % | +12.7 % | +16.9 % |
| und-2023-03-05 | 7182 | -11.1 % | -6.2 % | +1.3 % | -6.1 % | -3.1 % |
| und-2023-04-02 | 5651 | +7.9 % | +11.4 % | +10.9 % | +4.1 % | +6.5 % |
| und-2024-fullscale | 4370 | +14.5 % | +18.3 % | +25.3 % | +19.2 % | +22.4 % |
| und-2024-scale | 740 | +1.7 % | +1.8 % | +10.3 % | +6.1 % | +6.5 % |
| wert-prometheus-2022 | 12780 | -11.0 % | +0.4 % | -0.2 % | -7.1 % | -2.3 % |
| **mean \|e\| / bias** | | 7.5 / +1.2 | 9.0 / +7.3 | 12.8 / +12.7 | 8.9 / +5.2 | 10.2 / +8.6 |

Errors are against the measured apogee as the altimeter reads it (the error table below). "Bowshock like-for-like" flies OpenRocket's inputs: the `.ork`'s own finishes and OpenRocket's exported thrust curve. "Bowshock, scorecard headline" is the flight as the scorecard flies it
(one finish rule: the app's default 20 µm; the catalogue motor at its certified impulse; the flight's logged site; Prometheus at its sourced mass, entry 19). **Bowshock is the furthest of the three programs from the measured apogee on these seven flights**: headline 12.8 % / +12.7 %, like-for-like 9.0 % / +7.3 %, against OpenRocket 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % (30.5 µm; 10.2 % / +8.6 % at 10.2 µm, §2.2). At the same inputs Bowshock flies about 6 % above OpenRocket and 3.4-8.0 % above RASAero II, and the gap is made in the coast (§3). Unreliable fixtures do not explain this: the three programs fly the same fixtures at the same masses. **The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for every program** (§1, sun-heated bay temperature). OpenRocket's figure above is the stored simulation, which flies Prometheus at the `.ork`'s 18.47 kg; Bowshock and RASAero II fly the sourced 20.65 kg (§2.2).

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
| hyperion-ii | 9353 | 9853 | 9853 | 10873 | 11490 | 10873 | 11490 | 11892 |
| itzamna-lonestar-2026 | 9550 | 9560 | 9567 | 10286 | 10286 | 11450 | 12234 | 12038 |
| und-2023-03-05 | 7182 | 6386 | 6386 | 6737 | 7138 | 6737 | 7138 | 7162 |
| und-2023-04-02 | 5651 | 6094 | 6094 | 6291 | 6375 | 6012 | 6288 | 6419 |
| und-2024-fullscale | 4370 | 5003 | 4998 | 5169 | 5410 | 5169 | 5410 | 5347 |
| und-2024-scale | 740 | 752 | 752 | 753 | 766 | 753 | 766 | 782 |
| wert-prometheus-2022 | 12780 | 12457 | 12463 | 14056 | 14726 | 14056 | 14726 | 14023 |

### Error against the measured apogee (%), as the altimeter reads it

Every flight here was measured by a barometric altimeter; each model's geometric apogee is converted in the atmosphere it flew. Last two rows: mean |error| and bias (mean signed error). `OR stored raw` is OpenRocket's geometric apogee against the pressure altitude, the comparison behind the first 6.2 % / +2.3 % figure.

| flight | OR stored | OR wind | BS like-for-like | BS finish table | BS 60 um | BS 20 um | BS fixture | OR stored raw |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +5.4 | +5.4 | +16.3 | +22.9 | +16.3 | +22.9 | +18.2 | +5.3 |
| itzamna-lonestar-2026 | +1.2 | +1.3 | +8.9 | +8.9 | +21.3 | +29.6 | +23.3 | +0.1 |
| und-2023-03-05 | -11.1 | -11.1 | -6.2 | -0.6 | -6.2 | -0.6 | +1.3 | -11.1 |
| und-2023-04-02 | +7.9 | +7.9 | +11.4 | +12.8 | +6.4 | +11.3 | +10.9 | +7.8 |
| und-2024-fullscale | +14.5 | +14.4 | +18.3 | +23.8 | +18.3 | +23.8 | +25.3 | +14.5 |
| und-2024-scale | +1.7 | +1.7 | +1.8 | +3.6 | +1.8 | +3.6 | +10.3 | +1.7 |
| wert-prometheus-2022 | -11.0 | -10.9 | +0.4 | +5.2 | +0.4 | +5.2 | -0.2 | -2.5 |
| **mean \|e\|** | 7.5 | 7.5 | 9.0 | 11.1 | 10.1 | 13.9 | 12.8 | 6.2 |
| **bias** | +1.2 | +1.2 | +7.3 | +11.0 | +8.3 | +13.7 | +12.7 | +2.3 |

* OpenRocket's stored simulations: **7.5 % mean error, +1.2 % bias**. Bowshock on OpenRocket's inputs: **9.0 % / +7.3 %**. The headline Bowshock flight (20 µm everywhere): 12.8 % / +12.7 %; the difference to the like-for-like column is the finish (the `.ork`s' 60 µm against 20 µm), the catalogue motor against OpenRocket's exported curve, the logged site, and Prometheus's mass. The columns "BS finish table", "BS 60 µm" and "BS 20 µm" are the like-for-like flight at other finishes: **20 µm everywhere gives +13.7 % bias, 60 µm everywhere +8.3 %, the `.ork`'s own finishes +7.3 %**, so on these seven flights the rougher skin is nearer the measurements.
* The two finish rules pull the same way and should be read together: the RASAero II setting is not used in the headline because it is "a program setting, not an observation of the rocket", and OpenRocket's own 60 µm is a program default too; flying it lowers the seven-flight bias from +12.7 % to +7.3 %.

### Bowshock against OpenRocket, same inputs (geometric apogee, %)

| flight | like-for-like vs OR wind | like-for-like vs OR stored | 60 um vs OR wind | 20 um vs OR wind | finish table vs OR wind | peak speed, LfL vs OR (%) | peak Mach OR \| BS | measured peak speed m/s |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +10.3 | +10.3 | +10.3 | +16.6 | +16.6 | +3.0 | 0.909 \| 0.936 | 273 |
| itzamna-lonestar-2026 | +7.5 | +7.6 | +19.7 | +27.9 | +7.5 | +2.6 | 0.966 \| 0.991 | 334 |
| und-2023-03-05 | +5.5 | +5.5 | +5.5 | +11.8 | +11.8 | +2.0 | 0.704 \| 0.718 | 272 |
| und-2023-04-02 | +3.2 | +3.2 | -1.3 | +3.2 | +4.6 | +1.3 | 0.625 \| 0.634 | 230 |
| und-2024-fullscale | +3.4 | +3.3 | +3.4 | +8.2 | +8.2 | +1.6 | 0.571 \| 0.581 | 170 |
| und-2024-scale | +0.1 | +0.1 | +0.1 | +1.9 | +1.9 | +0.2 | 0.194 \| 0.194 | 62 |
| wert-prometheus-2022 | +12.8 | +12.8 | +12.8 | +18.2 | +18.2 | +5.0 | 1.007 \| 1.054 | 318 |

Like-for-like Bowshock minus OpenRocket wind: mean +6.1 %, mean |difference| 6.1 %, range +0.1 .. +12.8 %.

Bowshock minus OpenRocket on identical inputs: **mean +6.1 %**, range +0.1 to +12.8 %, peak speed +0.2 to +5.0 %.

### Walk from the scorecard fixture to the like-for-like run (geometric apogee, ft)

Each column changes one input of the one before it: 1 the fixture; 2 OpenRocket's launch conditions (site, rod, wind, atmosphere, latitude), still the fixture's catalogue motor; 3 OpenRocket's exported thrust curve **and** the `.ork`'s own finishes (= like-for-like; the scorecard fixture flies the app's default finish, so this step changes the finish as well as the motor curve). The last column is the like-for-like run with Bowshock's finish table for the same names instead of the `.ork`'s own roughness.

| flight | 1 fixture | 2 + OR conditions | 3 + OR motor curve | OR wind | step 1→2 | 2→3 | remaining vs OR | like-for-like with Bowshock's finish table | its effect |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 11892 | 11605 | 10873 | 9853 | -2.4 | -6.3 | +10.3 | 11490 | +5.7 |
| itzamna-lonestar-2026 | 12038 | 11616 | 10286 | 9567 | -3.5 | -11.5 | +7.5 | 10286 | +0.0 |
| und-2023-03-05 | 7162 | 7111 | 6737 | 6386 | -0.7 | -5.3 | +5.5 | 7138 | +6.0 |
| und-2023-04-02 | 6419 | 6261 | 6291 | 6094 | -2.5 | +0.5 | +3.2 | 6375 | +1.3 |
| und-2024-fullscale | 5347 | 5386 | 5169 | 4998 | +0.7 | -4.0 | +3.4 | 5410 | +4.7 |
| und-2024-scale | 782 | 779 | 753 | 752 | -0.4 | -3.3 | +0.1 | 766 | +1.7 |
| wert-prometheus-2022 | 14023 | 13954 | 14056 | 12463 | -0.5 | +0.7 | +12.8 | 14726 | +4.8 |

Step 1→2 (OpenRocket's launch conditions) is −3.5 to +0.7 %; step 2→3 changes the thrust curve and the finish (header above).

### The flight's own day: OpenRocket and Bowshock in the fixture's site conditions

OpenRocket re-run with the fixture's own altitude, temperature, wind, rod (the scorecard's `launch`, standard pressure at the site; no gusts) against the scorecard's Bowshock run. This is **not** like-for-like: OpenRocket flies the .ork's own finishes and mass; Bowshock flies the scorecard fixture (the app's 20 µm default finish, the sourced 20.65 kg dry mass for Prometheus, the fixture's catalogue motor at its certified impulse) where OpenRocket flies the exported curve. The like-for-like pair is the table above. Apogee as the altimeter reads it.

| flight | measured | OR fixture-day | BS fixture | BS − OR (%) | OR error | BS error | OR peak v m/s | BS peak v m/s |
|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 9351 | 11051 | +18.2 | -0.0 | +18.2 | 309.1 | 323.3 |
| itzamna-lonestar-2026 | 9550 | 9660 | 11777 | +21.9 | +1.1 | +23.3 | 326.6 | 328.4 |
| und-2023-03-05 | 7182 | 6510 | 7274 | +11.7 | -9.4 | +1.3 | 238.7 | 246.4 |
| und-2023-04-02 | 5651 | 6054 | 6270 | +3.6 | +7.1 | +10.9 | 212.6 | 215.6 |
| und-2024-fullscale | 4370 | 5083 | 5476 | +7.7 | +16.3 | +25.3 | 191.8 | 196.0 |
| und-2024-scale | 740 | 784 | 817 | +4.1 | +6.0 | +10.3 | 65.2 | 66.4 |
| wert-prometheus-2022 | 12780 | 11400 | 12753 | +11.9 | -10.8 | -0.2 | 349.3 | 337.7 |


### 2.1 What the measured apogee and peak speed imply


OpenRocket's thrust curve and finishes, the fixture's site (the scorecard's `launch`), no gusts. `k Cd`: the factor on every drag term that gives the measured apogee (as the altimeter reads it); `m`: the factor on the dry mass that gives it. The peak speed (m/s) each predicts is beside the measured one, which is a GPS ground speed or the altimeter's own velocity (see the fixtures).

| flight | measured apogee ft | BS apogee as read (k = 1, m = 1) | k Cd | peak v at k Cd | m | peak v at m | peak v at k = 1, m = 1 | measured peak v | OR fixture-day peak v |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 10348 | 1.28 | 313 | 1.15 | 286 | 318 | 273 | 309 |
| itzamna-lonestar-2026 | 9550 | 10472 | 1.20 | 329 | 1.18 | 300 | 336 | 334 | 327 |
| und-2023-03-05 | 7182 | 6891 | 0.90 | 246 | 0.93 | 257 | 244 | 272 | 239 |
| und-2023-04-02 | 5651 | 6294 | 1.38 | 213 | 1.11 | 197 | 216 | 230 | 213 |
| und-2024-fullscale | 4370 | 5253 | 1.65 | 187 | 1.19 | 167 | 195 | 170 | 192 |
| und-2024-scale | 740 | 789 | 1.56 | 65 | 1.04 | 63 | 66 | 62 | 65 |
| wert-prometheus-2022 | 12780 | 12857 | 1.01 | 366 | 1.03 | 362 | 367 | 318 | 349 |

`k Cd` is the factor on every Bowshock drag term, and `m` the factor on the dry mass, that would each alone reproduce the measured apogee. Either closes every apogee, so the seven flights cannot say which is wrong. The peak speed separates them only where the logged speed is a measurement of the peak (the four UND speeds are barometer derivatives taken while the barometer lags, so they are reference only, `docs/validation.md`):

* **Hyperion**: the mass hypothesis gives 286 m/s, the drag hypothesis 313, measured 273: *mass is nearer* (the vehicle also has air brakes whose state was not logged, fixture `confidence_reason`).
* **Itzamna**: 300 against 329, measured 334: *drag is nearer*, but that flight tilted 38° at burnout against the model's 13° (entry 19), which neither factor represents.
* **Prometheus**: 362 and 366 against 318: neither; the sourced launch mass (13.93 kg dry, RocketPy's simulation of the flight) takes the scorecard run to +6.1 % in peak speed (entry 19).

### 2.2 RASAero II on the seven `.ork` flights

RASAero II 1.0.2.0 (driven in a Windows VM, `tools/compare-rasaero/vm/`) flew each `.ork` flight as the scorecard flies it: the fixture's site, rail and wind, the launch weight and CG as Bowshock flies them, its own curve of the same motor. RASAero II has eight sand roughnesses, none of them 20 µm: its two nearest finishes, **Rough Camouflage Paint (30.5 µm)** and **Camouflage Paint (10.2 µm)**, bracket Bowshock's 20 µm *roughness* (not its apogee, see below). Numbers are `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, unchanged:

The scorecard's flight of each fixture (its site, rail, wind; launch mass and CG as Bowshock flies them), flown by RASAero II 1.0.2.0 with its own curve of the same motor. Bowshock flies 20 um; RASAero II's two nearest finishes are Rough Camouflage Paint (30.5 um) and Camouflage Paint (10.2 um). OpenRocket is its flight of the fixture's day with the `.ork`'s own finishes and mass. Each geometric apogee is converted to the altimeter's reading in the fixture's atmosphere.

| flight | measured | Bowshock 20 um | OpenRocket | RASAero II 30.5 um | RASAero II 10.2 um | Bowshock error | OpenRocket error | RASAero II error (30.5 um) | (10.2 um) |
|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 9353 | 11051 | 9351 | 10029 | 10613 | +18.2 | -0.0 | +7.2 | +13.5 |
| itzamna-lonestar-2026 | 9550 | 11777 | 9660 | 10761 | 11163 | +23.3 | +1.1 | +12.7 | +16.9 |
| und-2023-03-05 | 7182 | 7274 | 6510 | 6741 | 6959 | +1.3 | -9.4 | -6.1 | -3.1 |
| und-2023-04-02 | 5651 | 6270 | 6054 | 5883 | 6018 | +10.9 | +7.1 | +4.1 | +6.5 |
| und-2024-fullscale | 4370 | 5476 | 5083 | 5209 | 5349 | +25.3 | +16.3 | +19.2 | +22.4 |
| und-2024-scale | 740 | 817 | 784 | 785 | 788 | +10.3 | +6.0 | +6.1 | +6.5 |
| wert-prometheus-2022 | 12780 | 12753 | 11400 | 11867 | 12491 | -0.2 | -10.8 | -7.1 | -2.3 |

### The same flights: geometric apogee (ft) and peak speed (ft/s), program against program

`BS at 30.5 um` is Bowshock at the roughness of RASAero II's headline finish, the like-for-like pair. `design` is the `.ork`'s own finish and mass in both (RASAero II's nearest finish to the one covering most of the airframe; the headline's file when that is the same).

| flight | BS 20 um | BS at 30.5 um | RASAero II 30.5 um | BS − RASAero II (%) | RASAero II 10.2 um | BS design | RASAero II design (finish) | peak speed: measured | BS | OpenRocket | RASAero II | BS − RASAero II (%) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | 11892 | 11660 | 10793 | +8.0 | 11421 | 11260 | 10793 (Rough Camouflage Paint) | 897 | 1061 | 1014 | 1036 | +2.0 |
| itzamna-lonestar-2026 | 12038 | 11756 | 11000 | +6.9 | 11411 | 10139 | 9945 (Cast Iron (Very Rough)) | 1095 | 1077 | 1071 | 1116 | -3.9 |
| und-2023-03-05 | 7162 | 7014 | 6638 | +5.7 | 6852 | 6761 | 6638 (Rough Camouflage Paint) | 893 | 808 | 783 | 796 | +1.1 |
| und-2023-04-02 | 6419 | 6319 | 6023 | +4.9 | 6162 | 6416 | 6023 (Rough Camouflage Paint) | 755 | 707 | 698 | 699 | +0.9 |
| und-2024-fullscale | 5347 | 5259 | 5086 | +3.4 | 5223 | 5107 | 5086 (Rough Camouflage Paint) | 559 | 643 | 629 | 642 | -0.1 |
| und-2024-scale | 782 | 777 | 752 | +3.4 | 755 | 768 | 752 (Rough Camouflage Paint) | 203 | 218 | 214 | 216 | +0.8 |
| wert-prometheus-2022 | 14023 | 13797 | 13050 | +5.7 | 13735 | 14138 | 13901 (Rough Camouflage Paint) | 1043 | 1108 | 1146 | 1085 | +1.7 |

Apogee, mean |error| / bias over the seven flights (percent, as the altimeter reads): **OpenRocket 7.2 / +1.5**, RASAero II at 30.5 µm 8.9 / +5.2, at 10.2 µm 10.2 / +8.6, Bowshock at 20 µm 12.8 / +12.7 (the OpenRocket figure is its flight of the fixture's day, which differs a little from its stored simulation's 7.5 % / +1.2 %).

* **Apogee: OpenRocket is nearer the measured apogee on average and on Hyperion, Itzamna and UND 2024 full-scale**; Bowshock is nearest on UND 2023-03-05 (+1.3 %) and Prometheus (−0.2 %); RASAero II (30.5 µm) on UND 2023-04-02 (+4.1 %); UND 2024 subscale is a tie (OpenRocket +6.0 %, RASAero II +6.1 %).
* **Peak speed**, where the logged speed is a measurement (Hyperion, Itzamna, Prometheus; the four UND speeds are barometer derivatives and are reference only), error against measured:

| flight | measured ft/s | Bowshock | OpenRocket | RASAero II (30.5 µm) |
|---|---|---|---|---|
| hyperion-ii | 897 | 1061 (+18.3 %) | 1014 (+13.0 %) | 1036 (+15.5 %) |
| itzamna-lonestar-2026 | 1095 | 1077 (-1.6 %) | 1071 (-2.2 %) | 1116 (+1.9 %) |
| wert-prometheus-2022 | 1043 | 1108 (+6.2 %) | 1146 (+9.9 %) | 1085 (+4.0 %) |
| **mean \|e\| / bias** | | 8.7 / +7.6 | 8.4 / +6.9 | 7.1 / +7.1 |

  **RASAero II is nearest on peak speed on average** (7.1 %), OpenRocket and Bowshock about equal (8.4 % and 8.7 %); per flight OpenRocket is nearest on Hyperion, Bowshock on Itzamna (−1.6 %), RASAero II on Prometheus.
* **Same finish, same flight:** at RASAero II's 30.5 µm Bowshock's apogee is 3.4-8.0 % above RASAero II's on every flight (`BS − RASAero II`), and its peak speed within −3.9 … +2.0 %. RASAero II's smoother finish raises its apogee by 0.4-5.8 % (30.5 → 10.2 µm). The two finishes bracket Bowshock's *roughness*, not its apogee: Bowshock's 20 µm apogee is above RASAero II's at **both** finishes on all seven flights, +4.0 to +10.2 % above the 30.5 µm run and +2.1 to +5.5 % above the 10.2 µm run, which is smoother than Bowshock's.
* **The cause is not found.** Mass is the same in all three programs (the design file's; for Prometheus the sourced 20.65 kg in Bowshock and RASAero II, OpenRocket's stored run 18.47 kg), so a wrong flown mass moves them together and **cannot explain why Bowshock flies 3.4-8.0 % above RASAero II and about 6 % above OpenRocket at the same inputs**. That gap is made after burnout (peak speeds agree with RASAero II within −3.9 … +2.0 %), in the coast, where Bowshock's drag is lower than either program's [INFERENCE from the two columns]. All three read +13 … +18 % above Hyperion's measured peak speed (1061, 1014 and 1036 ft/s against 897), which a shared heavy flown mass would explain, but no flown mass is recorded: whether the rockets flew 13-20 % heavier (then OpenRocket under-predicts these flights by about 6 % [INFERENCE: its error less Bowshock's like-for-like error]) or the file masses are right and the programs lack drag is not decided by any measurement here. Candidates for Bowshock's part, each an open issue with its size in `docs/accuracy.md` §7: unmodelled excrescences (2-4 % of Cd), Itzamna's real finish, the fin leading-edge compressibility slope (Prometheus), Hyperion's friction-like +10 %. A base raised to OpenRocket's level is contradicted by free-flight base pressures and by the weighed Adventurer coast (`docs/research/base-drag.md`).
* **Design variants** (the `.ork`'s own finishes and mass, in the second table): RASAero II's nearest finish is Rough Camouflage Paint on six flights and Cast Iron (Very Rough, 254 µm) on Itzamna, whose parts are mostly 500 µm and 150 µm. Bowshock's design apogee is +0.4 … +6.5 % above RASAero II's design apogee on all seven flights (Hyperion +4.3, Itzamna +2.0, UND 2023-03-05 +1.9, UND 2023-04-02 +6.5, UND 2024 full-scale +0.4, UND 2024 subscale +2.1, Prometheus +1.7 %, computed from the `BS design` and `RASAero II design` columns); these are program-to-program, not measured.

## 3. Where the Bowshock and OpenRocket apogees differ: the drag-term walk

`flight_comparison decompose` flies Bowshock on a drag table in which one term is OpenRocket's static one and the rest are Bowshock's own, then on OpenRocket's whole static Cd, then with the jet model's base-drag credit switched off (`SimInput::jet_base_drag = false`; the thrust, including its rise with altitude, is unchanged). In that order (percent of OpenRocket's apogee; the sign is Bowshock's excess carried by the term):

Telescoping, in this order, from Bowshock like-for-like to OpenRocket (wind variant): take OpenRocket's base drag; then the rest of its static Cd (friction, pressure, fins, lugs); then remove Bowshock's exhaust-area credit (OpenRocket has none); what is left is not drag (mass, thrust, atmosphere, integration, attitude; Bowshock's rise of thrust with altitude is in it, OpenRocket has none). Percent of OpenRocket's apogee, the sign is Bowshock's excess carried by the term.

| flight | BS − OR (%) | base drag | friction, pressure, fins, lugs | exhaust credit | not drag |
|---|---|---|---|---|---|
| hyperion-ii | +10.3 | +8.6 | -0.3 | +1.4 | +0.6 |
| itzamna-lonestar-2026 | +7.5 | +6.4 | -0.5 | +1.7 | -0.0 |
| und-2023-03-05 | +5.5 | +6.3 | -2.9 | +1.8 | +0.2 |
| und-2023-04-02 | +3.2 | +4.0 | -2.6 | +1.6 | +0.3 |
| und-2024-fullscale | +3.4 | +4.0 | -2.2 | +1.3 | +0.4 |
| und-2024-scale | +0.1 | +1.0 | -1.2 | +0.3 | +0.0 |
| wert-prometheus-2022 | +12.8 | +7.9 | -1.0 | +2.0 | +3.8 |

* **Base drag carries most of the difference: +5.5 % on average (+1.0 to +8.6 %).** OpenRocket (Niskanen eq. 3.94 after Fleeman) takes `0.12 + 0.13 M²` on the base area: 0.132 at Mach 0.3 and 0.225 at 0.9 on Hyperion; Bowshock's law (entry 20: `0.040/√C_fB`, level to Mach 0.9) gives 0.076 and 0.079 (static table below). The measurements do not favour OpenRocket's level (`docs/research/base-drag.md`: free-flight base pressures, the weighed Adventurer coast), so this is the term that explains the difference, not the one to change.
* **Friction, pressure, fins and lugs together: −1.5 % on average (−2.9 to −0.3 %).** They cancel inside: at Mach 0.3 Bowshock's friction + fins + lugs is above OpenRocket's friction on all seven flights (Hyperion 0.360 against 0.319), the fin term alone four to six times OpenRocket's fin sets (Hyperion 0.083 against 0.018). The pressure term is larger in OpenRocket at Mach 0.9 (Hyperion 0.145 against 0.0025): that is the drag rise from Mach 0.8 to 1.0, as large a part of the −30 % total difference at Mach 0.9 as the base term (0.143 against 0.146 of Cd, static table).
* **The exhaust-area credit: +1.4 % on average (+0.3 to +2.0 %)**: the base drag the jet model removes while a motor burns; OpenRocket has none.
* **"Not drag" is small except on Prometheus**: +0.6, −0.0, +0.2, +0.3, +0.4, +0.0 and +3.8 %. It is not the mass: both programs fly the same one. It holds everything that is not drag, including **Bowshock's rise of thrust with altitude, which OpenRocket does not have** (entry 13), and the atmosphere (Prometheus, 306.5 K at 1401 m, cools faster in OpenRocket's atmosphere than the standard lapse Bowshock uses; [INFERENCE: not isolated by a run]). The altitude thrust is therefore worth less than a few percent on these flights, but it is **not** separated from the rest by this table.

### 3.1 Apogee carried by each drag term, per flight

**hyperion-ii**
| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |
|---|---|---|---|
| Bowshock like-for-like | 3314.0 | +0.0 | +10.3 |
| Bowshock, no exhaust credit | 3292.3 | -21.7 | +9.6 |
| OR base drag | 3055.6 | -258.3 | +1.7 |
| OR everything but base (friction, pressure, fins, lugs) | 3315.7 | +1.8 | +10.4 |
| OR whole static Cd | 3064.2 | -249.8 | +2.0 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 3021.1 | -292.9 | +0.6 |
| BS friction ×0.9 | 3392.6 | +78.6 | +13.0 |
| BS pressure ×0.9 | 3311.4 | -2.5 | +10.3 |
| BS base ×0.9 | 3333.3 | +19.3 | +11.0 |
| BS fins ×0.9 | 3343.7 | +29.7 | +11.3 |
| BS lugs ×0.9 | 3312.4 | -1.5 | +10.3 |
| BS every term ×0.9 | 3452.7 | +138.8 | +15.0 |
| BS every finish 20 um | 3502.1 | +188.1 | +16.6 |
| BS every finish 60 um | 3314.0 | +0.0 | +10.3 |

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
| Bowshock like-for-like | 4284.2 | +0.0 | +12.8 |
| Bowshock, no exhaust credit | 4249.4 | -34.8 | +11.9 |
| OR base drag | 3983.9 | -300.3 | +4.9 |
| OR everything but base (friction, pressure, fins, lugs) | 4319.5 | +35.4 | +13.7 |
| OR whole static Cd | 4020.8 | -263.3 | +5.8 |
| OR whole static Cd, no exhaust credit (the closure: what is not drag) | 3943.7 | -340.5 | +3.8 |
| BS friction ×0.9 | 4365.5 | +81.4 | +14.9 |
| BS pressure ×0.9 | 4280.8 | -3.4 | +12.7 |
| BS base ×0.9 | 4320.8 | +36.7 | +13.7 |
| BS fins ×0.9 | 4334.9 | +50.7 | +14.1 |
| BS lugs ×0.9 | 4281.9 | -2.3 | +12.7 |
| BS every term ×0.9 | 4470.3 | +186.1 | +17.7 |
| BS every finish 20 um | 4488.6 | +204.4 | +18.2 |
| BS every finish 60 um | 4284.2 | +0.0 | +12.8 |

### 3.2 Static Cd against Mach, Hyperion-II


OpenRocket: its calculator's rocket-level friction (body and fins), pressure and base. Bowshock: friction | pressure | base | fins | lugs, then friction + fins + lugs (the friction-type terms) for the comparison, and the power-on total at the matched exhaust of this site (thrust = the nozzle's ambient pressure force at Mach 2.5 flow).

| Mach | OR total | BS total | Δ | OR friction | BS friction+fins+lugs | Δ | OR pressure | BS pressure | OR base | BS base | Δ | BS power-on total | BS friction \| fins \| lugs | OR fin sets (components) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.1 | 0.4481 | 0.4357 | -2.8 | – | 0.3596 | – | – | 0.0000 | 0.1213 | 0.0761 | -37.2 | 0.3976 | 0.2761 \| 0.0800 \| 0.0034 | – |
| 0.3 | 0.4610 | 0.4364 | -5.3 | 0.3193 | 0.3600 | +12.8 | 0.0100 | 0.0000 | 0.1317 | 0.0764 | -42.0 | 0.3982 | 0.2739 \| 0.0827 \| 0.0035 | 0.0181 |
| 0.5 | 0.4890 | 0.4389 | -10.2 | – | 0.3618 | – | – | 0.0000 | 0.1525 | 0.0771 | -49.5 | 0.4004 | 0.2695 \| 0.0888 \| 0.0036 | – |
| 0.6 | 0.5107 | 0.4414 | -13.6 | – | 0.3640 | – | – | 0.0000 | 0.1668 | 0.0775 | -53.5 | 0.4027 | 0.2664 \| 0.0939 \| 0.0037 | – |
| 0.7 | 0.5403 | 0.4456 | -17.5 | – | 0.3676 | – | – | 0.0000 | 0.1837 | 0.0780 | -57.5 | 0.4066 | 0.2628 \| 0.1010 \| 0.0038 | – |
| 0.8 | 0.5841 | 0.4525 | -22.5 | – | 0.3738 | – | – | 0.0000 | 0.2032 | 0.0786 | -61.3 | 0.4132 | 0.2587 \| 0.1112 \| 0.0039 | – |
| 0.9 | 0.6667 | 0.4679 | -29.8 | 0.2961 | 0.3861 | +30.4 | 0.1453 | 0.0025 | 0.2253 | 0.0794 | -64.8 | 0.4282 | 0.2540 \| 0.1280 \| 0.0041 | 0.0618 |
| 1.0 | 0.6508 | 0.6781 | +4.2 | 0.2803 | 0.4481 | +59.9 | 0.1205 | 0.0200 | 0.2500 | 0.2100 | -16.0 | 0.6053 | 0.2405 \| 0.2034 \| 0.0043 | 0.0527 |
| 1.1 | 0.6947 | 0.7633 | +9.9 | – | 0.5027 | – | – | 0.0407 | 0.2273 | 0.2200 | -3.2 | 0.7801 | 0.2269 \| 0.2714 \| 0.0044 | – |
| 1.2 | 0.6356 | 0.7307 | +15.0 | 0.2558 | 0.4658 | +82.0 | 0.1714 | 0.0399 | 0.2083 | 0.2250 | +8.0 | 0.7823 | 0.2195 \| 0.2418 \| 0.0045 | 0.0560 |
| 1.5 | 0.5430 | 0.6469 | +19.1 | – | 0.4228 | – | – | 0.0367 | 0.1667 | 0.1875 | +12.5 | 0.6900 | 0.1967 \| 0.2214 \| 0.0046 | – |
| 2.0 | 0.4707 | 0.5611 | +19.2 | 0.1873 | 0.3802 | +103.0 | 0.1584 | 0.0359 | 0.1250 | 0.1450 | +16.0 | 0.5690 | 0.1607 \| 0.2147 \| 0.0048 | 0.0608 |
| 3.0 | 0.3735 | 0.4371 | +17.0 | 0.1230 | 0.3134 | +154.9 | 0.1672 | 0.0337 | 0.0833 | 0.0900 | +8.0 | 0.4260 | 0.1055 \| 0.2031 \| 0.0049 | 0.0605 |

The other six flights are in `<workdir>/decompose.md`. The base columns cross at Mach 1.0-1.2: Bowshock's base term is 37-65 % below OpenRocket's from Mach 0.1 to 0.9 on Hyperion and 8-16 % above it from Mach 1.2 to 2 (the Aeroprediction mean curve against Fleeman's `0.25/M`).

### 3.3 What the flight logs say about the coast Cd

The coast-phase Cd the flight logs imply, `D/m = −dV/dt − g sin γ` after burnout, `Cd_eff = 2 m (D/m) / (ρ V² A_ref)` with OpenRocket's burnout mass and reference area (the flown mass is unknown: **±5 % systematic**), by Mach bin
(`tools/flight-comparison/coast-logs/coast_<id>.csv` and `.md`, with the method, the raw-log URLs and the noise; the OpenRocket and Bowshock columns are the coast means of `decompose.md`, bins of 0.05 averaged in pairs; bins below Mach 0.2 are not resolved and are not shown; the UND flights are noise-limited and not shown):

| flight | Mach | measured Cd_eff | OpenRocket | Bowshock | measured / OR | measured / BS |
|---|---|---|---|---|---|---|
| Hyperion-II | 0.2-0.3 | 0.390 | 0.457 | 0.436 | 0.85 | 0.89 |
| Hyperion-II | 0.4-0.5 | 0.393 | 0.481 | 0.438 | 0.82 | 0.90 |
| Hyperion-II | 0.6-0.7 | 0.404 | 0.524 | 0.443 | 0.77 | 0.91 |
| Prometheus | 0.2-0.3 | 0.362 | 0.409 | 0.397 | 0.89 | 0.91 |
| Prometheus | 0.4-0.5 | 0.311 | 0.434 | 0.400 | 0.71 | 0.78 |
| Prometheus | 0.6-0.7 | 0.312 | 0.481 | 0.407 | 0.65 | 0.77 |
| Prometheus | 0.8-0.9 | 0.315 | 0.581 | 0.427 | 0.54 | 0.74 |
| Itzamna | 0.2-0.3 | 0.416 | 0.585 | 0.565 | 0.71 | 0.74 |
| Itzamna | 0.4-0.5 | 0.473 | 0.601 | 0.562 | 0.79 | 0.84 |
| Itzamna | 0.6-0.7 | 0.485 | 0.625 | 0.560 | 0.78 | 0.87 |
| Itzamna | 0.8-0.9 | 0.524 | 0.668 | 0.556 | 0.78 | 0.94 |

* **Which Bowshock this is.** The Bowshock column is the like-for-like flight at the `.ork`'s own finishes (60 µm on most parts), at OpenRocket's burnout mass, not the 20 µm headline of §2. Against the **headline model at the fixture's mass** the measured coast `CdA/m` is 1.10 on Hyperion, 1.28 on Itzamna and 0.83 on Prometheus (0.95 at its sourced mass), and 1.05, 1.28 and 1.02 after the base law of entry 20 (`docs/research/flight-bias-cause.md` §4, `docs/research/base-drag.md` §4.2). Itzamna's 1.28 is the 20 µm default on a rocket whose file says 150-500 µm: 0.75-0.93 at the file's finishes.
* **Level:** at OpenRocket's burnout mass the measured coast Cd is below both programs on these three flights (Bowshock's: 9-11 % below on Hyperion, 9-26 % on Prometheus, 6-26 % on Itzamna, from the table). Cd scales with the flown mass, which no flight records. This page argues for 13-21 % more mass than the files on several of these rockets (§2.1; Prometheus's sourced mass is 12 % above OpenRocket's 18.47 kg): with it the measured values rise by that factor, to about 1.0-1.1 of Bowshock's on Hyperion, and the table says nothing against Bowshock's drag. The bin-to-bin scatter of the measured Cd is 5-10 % (`coast_hyperion-ii.md`), so single bins are not firm.
* **Mach dependence:** from Mach 0.2-0.3 to 0.6-0.7 OpenRocket's coast Cd rises +15 % (Hyperion), +18 % (Prometheus) and +7 % (Itzamna); Bowshock's +2 %, +3 % and −1 %; the measured one +4 %, −14 % and +17 %. Hyperion is nearer Bowshock; Prometheus fits neither program; Itzamna's rise (GPS ground speed in a 6.7 m/s wind) is beyond OpenRocket's.
* So the logs do **not** show that Bowshock's coast drag is too low, and they do not show it is right: against the headline model the measured drag is 1-2 % high on the weighed airframe, 5-10 % high on Hyperion, high on Itzamna at 20 µm and 5-17 % low on Prometheus, and Bowshock's coast drag is below RASAero II's and OpenRocket's on all seven flights (§2.2). They do not choose between the base-drag laws of the programs on level; the weighed airframe and the free-flight base pressures do (`docs/research/base-drag.md`).

### 3.4 Where the +7.3 % is made

The flights with a flight log were split into boost and coast (`docs/aero-changelog.md` entry 19; the per-flight table is in `docs/research/flight-bias-cause.md`). **That split is weak and not reproducible from the repository** (scratch scripts). Over the 21 flights with a log, at commit `5384615`: total +8.8 % = **+10.9 % made before burnout** and **−1.9 % in the coast**; the seven holdout flights +13.3 % = +17.8 % − 3.9 %. On the **six rows with unadjusted inertial data** (four 2022 Adventurer flights, Hyperion, Prometheus) it is **+8.8 / −1.4**; eight rows use an accelerometer closed with a fitted offset (±5 % in impulse per unit mass), four are UND barometer rows (the least reliable), and on 9 of the 18 rows with both numbers the coast part and the measured coast drag disagree in sign. The measured burnout speed is 8-26 % below Bowshock's on the rockets whose flown mass is unrecorded or doubtful (1-5 % on the one airframe that was weighed).
What this supports: the boost is short of impulse per unit mass on most logged flights (mass or delivered impulse; one flight has a sourced mass, Prometheus), the obsolete J570W file (not an `.ork` flight, fixed in entry 19) and trajectories the scorecard does not fly (Itzamna's 38° tilt at burnout). What it does **not** support is "the drag is right": a mass error is shared by all three programs and cannot explain why Bowshock flies above the other two at the same inputs (§2.2, §3).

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
* OpenRocket 23.09's results come from the harness (`tools/openrocket-harness`). The seven-flight OpenRocket side was not re-run for this regeneration (`SKIP_OPENROCKET=1`); the Bowshock side was re-flown. OpenRocket varies about 1 % run to run on staged rockets (`docs/openrocket-comparison.md`).
* RASAero II was not re-run for the 21-flight tables of §4: those numbers are its stored outputs (apogees and speeds of its example files and its comparison page). The seven `.ork` flights of §2.2 were flown in RASAero II 1.0.2.0 in a Windows VM.
* Three RASAero II fixtures were not flown: `ezi-65-j450st` (no motor J450) and `rabia` (no motor L1080) are missing from the local `rasp.eng`; `hmc-e190-h148r` is not a RASAero II fixture and its launch mass is unknown (17-22 % above the stated one by the accelerometer integral, `docs/aero-changelog.md` entry 19). `docs/validation.md` still lists the third with the RASP reason.
* Six of the 21 flights are "local": their motor curves exist only in RASAero II's own `rasp.eng` (not redistributable); they reproduce only with `BOWSHOCK_RASP_ENG`. (`docs/validation.md` and `run.sh` speak of "Mach 1.8-3.3" for them; Qu8k reaches Mach 3.6.)
* The importer and exporter changes of the working tree are not committed (§2, finishes).

## 6. What would complete this page

* The weighed launch mass of Hyperion and of the UND flights, which would decide mass against drag (§2.1).

## 7. How to regenerate this document

```sh
# Bowshock, OpenRocket (harness, headless), the RASAero II fixtures, the RASAero II runs of the seven .ork flights; WRITE_DOCS=1 also rewrites this page
WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the same, reusing the OpenRocket output in <workdir>/ref
SKIP_OPENROCKET=1 WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the 21 RASAero II fixtures flown in OpenRocket through the .ork exporter -> tools/flight-comparison/openrocket-on-rasaero.csv (needs the OpenRocket jar and java)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/openrocket-on-rasaero.sh
```

`run.sh` writes `table.md` (§2), `implied.md` (§2.1), `decompose.md` (§3), `rasaero.md` (§4) and `rasaero-ork.md` (§2.2; `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, the CSV being RASAero II's own, from the VM run), and `tools/flight-comparison/make_flight_comparison.py <workdir>` assembles this page from them. Every table is copied from those files, the CSV or `coast-logs/`; the mean and range lines under the tables, the three-way tables of §2 and §4 and the grouped statistics of §4 are computed by the script. The sentences around the tables quote numbers typed into the script: after a regeneration that moves them, read the prose beside each table (`git diff docs/flight-comparison.md` shows what moved).
