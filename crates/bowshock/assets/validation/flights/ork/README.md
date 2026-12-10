# OpenRocket-design flights (`kind: "ork"`)

Seven public flights whose rocket is an OpenRocket `.ork` design and whose measured apogee, and mostly peak speed, come from the flight computers' own logs. The files here are **not** read by the RASAero-derived harness in `../*.json` (that one reads only the `*.json` directly in `../`, with another schema); they have their own `kind: "ork"` schema, documented below.

Nothing here is the repository owner's own flight. Raw logs are not copied: each JSON carries the extracted numbers and the path and column of the log they were read from, in the source repository, so every number can be reproduced.

## Contents

| id | rocket, motor | peak Mach (source) | apogee ft AGL | apogee instrument | confidence |
|---|---|---|---|---|---|
| `hyperion-ii` | WERT Hyperion-II, Cesaroni M2505, 2025-08-21 | 0.78 (Blue Raven speed, computed) | 9353 | barometric (Blue Raven; TeleMega 9361; GPS 9646) | low |
| `itzamna-lonestar-2026` | UTRGV Itzamna, AeroTech M2500T (`.eng` supplied), Lonestar 2026 | 0.98 GPS ground speed, 1.02 Blue Raven (measured speed, computed) | 9550 | barometric (SRAD flight computer; Blue Raven summary 9543; GPS 9904) | medium |
| `und-2023-03-05` | UND ARC NASA SL full-scale, AeroTech L1420R | 0.81 (altimeter velocity, computed) | 7182 | barometric (2 StratoLoggers) | low |
| `und-2023-04-02` | same vehicle, flight 2 | 0.67 (altimeter velocity, computed) | 5651 | barometric (2 StratoLoggers) | low |
| `und-2024-fullscale` | UND 2024 design, L1420R, 2024-03-02 | 0.51 (altimeter velocity, computed) | 4370 | barometric (2 StratoLoggers) | low |
| `und-2024-scale` | UND 2024 half-scale, AeroTech HP-H182R | 0.19, below the set's 0.3 floor (altimeter velocity, computed) | 740 | barometric (StratoLogger) | medium |
| `wert-prometheus-2022` | WERT Prometheus ("Blue Streak Mk.2"), Cesaroni M1520, Spaceport America 2022-06-24 | 0.91 (TeleMetrum speed, computed) | 12780 | barometric (TeleMetrum + TeleMega; GPS 13555) | low |

`mach_source` is `measured` for all seven: the speed is logged and the Mach number is computed from it (the speed of sound from the pad temperature and a 6.5 K/km lapse, no wind correction); it is never taken from a simulation. The design's own simulated Mach, apogee and conditions are in `design_sim` for comparison, with the percentage differences.

## Files

* `<id>.json`: one flight.
* `*.ork`: the OpenRocket design, byte-for-byte as published (each is a zip or plain XML as in its source), with its SHA-256 in the JSON (`ork_sha256`). The UND files are the historical revisions named in their JSON (checked out from the repositories' Git LFS history by commit), not the repositories' current heads; the head revisions are different files.
* `motors/AeroTech_M2500T.eng`: the thrust curve the Itzamna team supplied. Every other motor is in the app's bundled thrust-curve catalogue (`file: null`; the importer reports all of them found).

## Schema

```text
kind                 "ork"
id, name, date       short id; description; flight date and time with the clock it came from
ork                  file in this directory
ork_sha256           SHA-256 of that file
configuration        0-based index of the flight's motor configuration, in file order of the <motorconfiguration> elements
                     (Prometheus is also named: 'Blue Streak'); configuration_id is its configid
motors[]             {designation, manufacturer (as the .ork spells them), file (relative to this directory, or null = bundled catalogue),
                      thrustcurve_id (ThrustCurve.org motorId of the catalogue motor)}
site                 altitude_ft (MSL), temperature_f, pressure_pa, rod_angle_deg, rod_length_ft, wind_mph, plus tilt_at_burnout_deg,
                     baro_pad_altitude_asl_ft, gps_latitude, gps_longitude where the logs give them. null = not recorded.
site_source          per field: where the value came from ('log: ...', 'ork simulation ...', 'not recorded').
                     Values taken from an .ork simulation are the team's assumption or record, not an instrument reading.
measured.apogee_ft   feet above the pad (AGL), the value I re-derived from the log (see "Datum and method")
measured.instrument  what measured it
measured.data        how the number was computed, with the raw column maximum and any spike or transient
measured.datum       "AGL (above the pad)"
measured.barometric_note   what the harness must do for a pressure altitude
measured.peak_velocity_fps, peak_velocity_instrument, peak_mach, peak_mach_method, burnout_s, burnout_source
measured.peak_velocity_unscored   optional: the reason the logged peak speed is not a measurement of the peak. The scorecard then lists the speed and its Mach number
                     for reference and does not score them (the four UND flights: a barometer's time derivative, taken while the barometer lags)
measured.log         path of the raw CSV in its source repository and the columns used
measured.source_stated_ft   an apogee stated by the source itself (summary file, PF2 header, spreadsheet), else null
measured.discrepancy        how the stated value, the raw maximum and the other instruments differ from apogee_ft
measured.other_instruments[]  {instrument, apogee_ft, log}: the cross-checks (second altimeter, GPS, logger-stated)
measured.descent    optional: the logged recovery phase (descent rates under the drogue and the main, descent time, the main's opening altitude, landing point), the canopies the model is flown with and the reason a device is unscored; keys and method in `../README.md` ("`measured.descent`") and `crates/bowshock-sim/tests/scorecard/descent.rs`
flown                {dry_mass_kg, source}: optional; the mass without the motor the rocket flew at, when a source states it. The headline flight flies it instead of the .ork's own mass (the design-setting flight keeps the .ork's)
mass_provenance      "design_file" for all seven (see the folder's README): the mass is the .ork's, or a source's simulation input (`flown`), not a weighing on the pad
design_sim           {apogee_ft, peak_mach, note}: the .ork's own simulation of this flight and how far it is from the measurement
confidence           "high" | "medium" | "low", with confidence_reason
mach_source          "measured" | "source sim" | "estimated"
notes, source        everything else; the source repository, commit and licence
```

All lengths in the JSON are feet, temperatures degrees F, wind mph, as in the RASAero fixtures; pressures are Pa. Metric values in prose (`2854 m`) are given with their conversion.

## Datum and method

* **Every apogee is above ground level (AGL), above the pad.** Barometric logs are zeroed at the pad by the instrument (StratoLogger, Blue Raven `Baro_Altitude_AGL`, Altus `height`) or by me (the Itzamna pressure log, against the mean pad pressure). GPS values are the GPS altitude less its pad value.
* **A barometric altitude is a pressure altitude**: the altimeter applies the standard atmosphere to the pressure change from the pad. On a day warmer or colder than standard it reads below or above the geometric height (here: Prometheus 93 F at 4,600 ft, GPS 6% above the barometer; Hyperion 94 F, 3%; Itzamna 66 F, 3.7%; UND 44-68 F, within about 2%). **The harness must convert the simulated geometric apogee to what the altimeter would indicate** (the existing `indicated_above_pad` conversion, from `site.temperature_f` and `site.altitude_ft`), or compare against the GPS cross-check, which is geometric. The pad temperatures are in-bay sensors (sun-heated on the hot days); air temperature was logged nowhere.
* **Spikes.** All the barometric logs show the ejection charge: one-sample spikes (+300 ft up to -1000 ft or worse) and, after the event, a plateau 10-20 ft above the pre-event trace. The apogee is never the raw maximum. UND (StratoLogger): the maximum of the 0.3 s ending at the logger's drogue-fire time (the PF2 header's `Drogue At`, less the programmed apogee delay on the delay-1-s secondary), less the mean of the first four samples. Blue Raven, TeleMega, TeleMetrum and the Itzamna pressure log: the maximum of a 5-sample median filter (a 9-sample rolling mean gives the same to a few feet). Where two altimeters flew, `apogee_ft` is their mean and both are listed.
* **Peak speed.** Blue Raven: the logged inertial velocity (Hyperion; the Itzamna Blue Raven log is corrupt, see its JSON, so its speed is the GPS ground speed). StratoLogger: the Velocity column, which is differentiated from the barometric altitude and lags. Altus: the `speed` column (filtered vertical velocity). Mach uses the speed of sound at the height of the peak from the pad temperature and a 6.5 K/km lapse; wind is ignored (GPS ground speed excludes it, the others are unmeasured).
* Every figure was extracted twice, by a Python script and by an independent awk (or a different filter), and agrees: Hyperion BR 9356.3 raw / 9352.3 rolling; Itzamna GPS 9903.5, pressure log 9549.7 median / 9549.3 rolling; the UND windows to the foot; Prometheus 12775.5 and 12784.1 rolling against 12775 and 12787.6 median.

## Confidence

`low` where the as-flown configuration is uncertain: the revision that flew is unrecorded, ballast or payload mass is unknown, air brakes may have actuated, the design differs from the flight by a lot (>10% in apogee), or the file is a conversion known not to be as flown. `medium` where the design is the team's own flight model and lands within a few percent but a caveat remains. Nothing here is `high`: none of these flights records the flown mass, and the logs of none of them give the launch-day air temperature profile or wind. Use them as trend and bracket checks, not accuracy tests. Each JSON's `confidence_reason` lists the specific reasons.

## Sources and licences

All sources are MIT-licensed on GitHub (licence checked through the GitHub licence API and the `LICENSE` files). The `.ork` files and the one `.eng` here are redistributed from them under their MIT terms: the copyright notices below must be kept with them.

| source | licence | copyright line | files used |
|---|---|---|---|
| <https://github.com/werocketry/Hyperion-II> @ `efda132` (2025-09-24) | MIT | Copyright (c) 2024 Western Engineering Rocketry Team | `ork/hyperion_II_v3.ork`, `flight-data/2025-08-21_primary_blueraven_lr.csv`, `flight-data/2025-08-21_redundant_telemega.csv` |
| <https://github.com/Lmx154/RL-RocketPy-Notebook> @ `80c9cd6` (2026-04-03) | MIT | Copyright (c) 2025 Luis Martinez (the `.ork`'s designer field reads "The Rocket Launchers", the UTRGV team) | `data/Lonestar_2026_Itzamina/Lonestar_2026_Itzamina.ork`, `.../FLGT0023_TRIMMED.CSV`, `.../UTRGV GPS _03-29-2026_08_47_14.csv`, `.../BlRv_SN2487_summary_03-29-2026_08_47_13_.csv`, `data/AeroTech_M2500T.eng` |
| <https://github.com/UND-ARC/RocketModels-2023> @ `922c084` | MIT | Copyright (c) 2022 University of North Dakota Advanced Rocketry Club | `NASA/OpenRocket/NASA_Rocket_FRR_L1420_Nose_Shift.ork` (154b08e), `NASA_Rocket_V3_L1420.ork` (a80a6f2), `NASA/Flight Data/Full Scale/2023_3_5_FRR/*` , `NASA/Flight Data/Full Scale 2; 4-2-2023/*` |
| <https://github.com/UND-ARC/Nasa-SLI-2024> @ `97bee76` | MIT | Copyright (c) 2023 University of North Dakota Advanced Rocketry Club | `OpenRocket/2024_NASA_L1420_Emergency.ork` (c14ddeb), `OpenRocket/2024_NASA_Scale_Post_Analysis_New_Motor.ork` (bf13790), `Data/Full Scale Launch 1/*`, `Data/Scale/Scale_Stratologger.*`, the scale analysis workbook |
| <https://github.com/RocketPy-Team/RocketPy> @ `d703905` | MIT | Copyright (c) 2018 Giovani Hidalgo Ceotto | `data/rockets/prometheus/*.csv` (WERT's TeleMetrum and TeleMega logs, added by PR #601) |
| <https://github.com/RocketPy-Team/RocketSerializer> @ `66d8ca8` | MIT | Copyright (c) RocketPy Team (the licence file's year is the literal "20XX") | `examples/WERT--Prometheus--2022/rocket.ork`, `parameters.json`, `thrust_source.csv` |

The GPL and CC BY 4.0 material in the survey of public flights (OpenRocket's example designs, the EuRoC data, the Rocket Flight Database) is not used here. Motors are the bundled catalogue's (ThrustCurve.org data; credit and terms as in `bowshock-motors`) except `motors/AeroTech_M2500T.eng`, digitised by the Itzamna team ("digitized by AWB on 11/3/2024 ... based on reload kit thrust curve"), which is in the MIT repository above.

## Revisions that were not copied

* Hyperion-II `hyperion_II_v2.ork` (sha256 `57cc891f1a73dff2...`, sim apogee 3031 m against v3's 3003 m): the repository holds v2 and v3 and does not say which flew; v3 is the later file and is the primary.
* UND 2023-03-05 flew a design earlier than `FRR_Nose_Shift`: `NASA_Rocket_V2_L1420.ork` of 2023-02-18 (commit f03730a, sha256 `c72d5ae4eedb7971...`); 2023-04-02 flew a design between `V3` of 2023-03-22 and the later `V3` (b09d8cf, sha256 `3044e715ba054c42...`) and `V4` (sha256 `a298a7afa5b86210...`); 2024 full-scale: `2024_NASA_L1420.ork` (sha256 `ada77961c3f8ad64...`, before the fin change). Their sims are in each JSON's `design_sim`.
* UND's other altimeter flights (the 2023 NASA SLI competition flight `NASAFLIGHT_Primary.csv`, 91 F pad, and the 2024 Huntsville raw altimeter file, 94 F pad) were not used: no `.ork` revision is tied to them.

## Known problems to be aware of

* The Itzamna Blue Raven LR CSV in the source repository is not the flight (3196 rows that repeat a short segment; maximum AGL 868 ft); the apogee comes from the SRAD flight computer's pressure log and the Blue Raven summary agrees (9543 against 9550 ft). Its date is unresolved (29 or 30 March 2026).
* The Itzamna `.eng` integrates to 9,056 N-s over 3.90 s; ThrustCurve lists the certified M2500T at 9,671 N-s over 3.85 s.
* UND's own demonstration altitude for 2023-03-05 (7303 ft) is a spike; the plateau is about 7182 ft.
* The Prometheus `.ork` is a RocketSerializer example; the survey that found it says such files are not as flown (a third-party audit I could not read). Its mass without motor is 11.75 kg where RocketPy's simulation of the flight, made with the team's data, has 13.93 kg; the headline flies the latter (`flown.dry_mass_kg`), and the TeleMetrum's accelerometer agrees with it (0.87 of the acceleration the `.ork`'s mass predicts; 18.47/20.65 = 0.89).
* The peak speeds of the four UND flights are the StratoLoggers' barometric derivative and are not scored (`measured.peak_velocity_unscored`).
* The site temperatures of Hyperion-II and Prometheus are sun-heated bay sensors: the barometric conversion made with them is 4-5 % too large against the GPS and the inertial height (Hyperion 3,076 m converted, 2,940 m GPS, 2,912 m inertial; Prometheus 4,304 / 4,132 / 4,121 m), so the scorecard's errors on these two flights are too small by that much. Not corrected: no air temperature was logged.
* Both 2023 altimeter PF2 headers read `Apogee: PWRLOSS` for 2023-03-05.
