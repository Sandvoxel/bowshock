# Flight-data validation rockets (DESIGN3D item 56)

Public rockets with a measured apogee, full geometry and a motor curve, flown by `flight_validation` (`crates/bowshock-analyze/src/analyze/cfd/tests/flights.rs`) and by the flight scorecard (`crates/bowshock-sim/tests/scorecard/flights.rs`). The first six (`byrum`, `cancer-descending`, `dont-debate-this`, `ion-drive`, `rabia-short-fin-can`, `torrent`) were the first set; the 11 added later are described under "Added fixtures" below. Subfolders: `ork/` (flights given as an OpenRocket file plus logged data; own schema, own README, not read by the two harnesses) and `pending/` (fixtures waiting for a motor curve). Flights listed as `sealed` in `crates/bowshock-sim/tests/data/validation/flights.toml` are skipped by `flight_validation` and every other test of that file (`fixtures()` drops them; `sealed_flights_are_not_flown_here` holds it) and are flown only by `scorecard --sealed`.

## What is in here

* `<id>.json`: one rocket. Lengths in inches, weights in pounds, altitudes in feet, temperature in degrees F, wind in mph, as the RASAero II files give them. `source` names the
  page and the example file the numbers were read from; `measured` is the flight's altitude above ground level with its instrument; `rasaero.table_ft` is the RASAero II
  prediction in the published comparison table and `rasaero.file_ft` the one stored in the example file (the two differ for some flights: the file is a later release).
* `tables/<id>.3d.json`, `tables/<id>.legacy.json`: the `CfdTable` the app's own `solve` made for the rocket (the 3D engine, `BOWSHOCK_ENGINE=3d`, and the legacy engine), written by
  `FLIGHTVAL_SOLVE=1`. Our own output.

## Sources and licence notes

* Measured apogees and the RASAero II predictions: Charles E. Rogers, *RASAero II Comparisons with Altitude Data*, <https://www.rasaero.com/comparisons-alt.htm>. Altitudes are facts
  cited with their source; the page is not copied. The same apogees are in the *Rocket Flight Database* (A. Yu, v1.2, <https://doi.org/10.5281/zenodo.19976138>, CC BY 4.0,
  <https://github.com/AidanSYu/rocket-flight-database>), which has no geometry and which we used to cross-check the table.
* Geometry, launch weight, centre of gravity, nozzle, launch site: the example `.CDX1` files of the free RASAero II download (<https://www.rasaero.com/dl_software_ii.htm>,
  `RASAero_II_Setup_Version_1.0.2.0.zip`, `Examples`). The files are not redistributed; the dimensions are transcribed (a fact, not a creative work) into our own format. The
  fin position follows the RASAero II manual (Fig. 38: the fin can is the last part of the body tube; the fin location is measured from the base).
* Rocket designs and flights belong to their builders (Corky Borgman, Steve Sawyer, Ray Kinsel, Mike Pasaretti, ...); only their published numbers are used.
* Motors: the app's bundled thrust-curve catalogue (ThrustCurve.org data, credit and terms as in `bowshock-motors`).

## What the harness does with the files

* **Motor.** A catalogue motor is flown as the app flies it: the data file's curve scaled to the motor's certified total impulse (`Motor::certified_scale`, `Motor::flown_points`), the file as it is when file and listing differ by more than 15 %, or when the motor comes from a fixture's own `.eng` or the local RASP file. Of the fixtures' motors this moves the AeroTech J570W (file 1033.8 N s, certified 973.1: thrust x 0.941; `byrum`, `raven`, `hmc-e190-j570w`, `hmc-adventurer-2022-j570w`), the K550W (1624.9 against 1539.1: x 0.947; `ion-drive`), the J510W (x 0.984), the N5800 (x 0.989), the J825R and I284W (x 1.013); the others by under 1 %. Both files are Tripoli's 1998 test-stand data; the J570W was re-tested by Tripoli on 9 Aug 2003 at 973.1 N s with 535.8 g of propellant (`docs/aero-changelog.md`, entries 17 and 19).
* **`mass_provenance`** (required, every fixture): where the mass the flight is flown at comes from. `launch_weight`: the launch weight of that flight as its flyer recorded it (the RASAero II comparison flights: `launch_weight_lb` of the example file). `dry_weighed`: the source weighed the rocket without its motor and the launch weight is that plus the catalogue motor's loaded mass (the Harvey Mudd course rockets; the E190's 1081.5 g carries no "with avionics" remark where the course's other rockets do, and its flight logs want 10-20 % more). `design_file`: the mass of a design or simulation file, with no record of what the rocket weighed on the pad (the `.ork` flights; Wildhorn, whose mass is its team's RASAero II file's). The scorecard reports the apogee error on all flights and on the `launch_weight` ones (`docs/validation.md`, "Two flight headlines"); a fixture without the key is not flown.
* The tables' `other` column (the build-up's rail buttons and lugs, the part the solver does not take) is re-derived from the fixture whenever a table is loaded (`refresh_other` in `flights.rs`): the column does not depend on the solve, so a stored table follows a fixture that gained a rail guide without a new solve. Byrum, Ion Drive and Rabia had no rail guide in the fixtures although the example files give one (0.375 in diameter, 0.3438 / 0.3438 / 0.5 in high; Rabia's is on the fin can); the tables stored for them were solved without it.
* The rail guide is one guide of the file, flown as two buttons (RASAero II's convention: "the software then calculates the rail guide drag based on two of the rail guides"), at 55 % and 85 % of the length.
* `nozzle_diameter_in` (the nozzle exit diameter of the example file's flight input) is flown when present and above 0 (`ThrustCurve::nozzle_diameter`, read by the jet model and the altitude thrust). Without it (or 0, as in Byrum, Cancer Descending, Ion Drive) the flight takes the exit from the thrust (`ThrustCurve::nozzle_exit_diameter`, 0.5-0.8 of the case) for the base drag while the motor burns. RASAero II's own values are 0 (Byrum, Cancer Descending, Ion Drive), 2.488 in (Don't Debate This, 64 % of its 98 mm case), 1.187 in (Rabia, 56 % of 54 mm) and 1.625 in (Torrent, 55 % of 75 mm).
* The last columns of the printed table read the geometric apogee as a barometric altimeter would (all six measured altitudes are barometric): the altimeter converts pressure to height with the standard atmosphere, so on a hot day (the fixtures' 80-100 F against the standard 9-11 C at these sites) it reads 5-9 % below the height of the rocket (`indicated_above_pad`, the hydrostatic column of the site's own temperature profile).

## Where the fixtures differ from the example files

* Cancer Descending: the fin is 3 in further forward (`te_to_base` 5.05 against the file's 2.0) and Don't Debate This 0.87 in (1.12 against 0.25): the 3D mesher refuses a fin tip that reaches behind the root trailing edge by more than half the root's distance to the base (DESIGN3D items 56, 73).
* Torrent: the file's 7 in fin can of 4.125 in is flown as the 4 in tube (a 1.25 slope step the 3D mesher refuses under a fin root).
* Ion Drive: the file measures the fin from the base of the body tube, which is the start of the 1.5 in boattail (its `Location` 12.25 less the 9.5 in chord = 2.75 in); the fixture measures from the base of the boattail, so its fin stands 1.5 in further aft than the file's. Not corrected: the drag build-up and the table do not depend on the fin station on a cylinder.
* Don't Debate This: the file's fin leading-edge radius (0.025 in) is not in the fixture.
* The motors' data files are the same as RASAero II's motor file (`J570W`, `M1297W`, `N5800-CS`, `K550W`, `L730`, `M1850GG`): same total impulse within 0.2 % and same burn time (since 2026-12-09 the harness flies them at their certified impulse, which RASAero II does not: J570W x 0.941, K550W x 0.947, see "What the harness does with the files"), except Torrent's, where the fixture's file (the thrust curve of ThrustCurve.org simfile 5f4294d20002e9000000010a) burns 3.30 s against 3.20 s, has the same propellant mass (3.375 kg) and a lighter case (4.5 kg total against 5.851 kg), which does not change the flight (the dry mass follows from the launch weight less the motor, so the burnout mass is the launch weight less the propellant either way).

## What is not validated

The fixtures are compared on apogee, peak speed (`measured.max_velocity_ft_s`) and time to apogee, and, for the fixtures that carry `measured.descent` (below), on the descent rates under the drogue and main canopies and on the descent time. Drift and landing position, parachute deployment and ejection timing, canopy inflation, and every flight whose log has no recovery phase are not validated.

### `measured.descent` (optional): the logged recovery phase

Read by the flight scorecard (`crates/bowshock-sim/tests/scorecard/descent.rs`, which documents every key) and ignored by the other harnesses. It holds what the flight's log says of the descent (`tools/flight-comparison/coast-logs/descent.py` extracts it from the logs `fetch-logs.sh` downloads; the logs are not in the repository), the canopies the model is flown with, and, for each device the scorecard cannot score, the reason. Rates are ft/s, positive down; altitudes are feet above the pad; `window_ft` is the height above the landing level over which the log's rate and the model's rate are both read as the least-squares slope of altitude against time. A canopy whose diameter or Cd the fixture does not state is **unscored**, not flown on a default (the `.ork` importer's 0.3 m and 0.8 are never used here): put `null` for the missing number. Where two sources disagree on a canopy, or the recovery visibly failed (`wert-prometheus-2022`, `hyperion-ii`), the device carries `unscored` with the reason. `cd_basis` is `stated` (a number in the design file or the source's report), `manufacturer` (below) or `auto` (the file says `auto`, which OpenRocket resolves to 0.8: the program's default, not a value for that canopy). **An `auto` Cd counts as not stated** (since 2026-12-10): the device is unscored with the reason "Cd is OpenRocket's default, not stated", and, like any canopy that is not described fully, it leaves the flight's other rates and its descent time unscored too, because the model's descent is then not the flight's. Until then four rates were scored on that default (the main of `und-2023-04-02`, the drogue and main of `und-2024-fullscale`, Wildhorn's drogue). `joints_tethered: true` flies every joint of an `.ork` design's recovery plan tied by shock cord (a design file that does not model its cords would otherwise let the model drop sections that were tied together in the flight). The model's main opens at `deploy_alt_flown_ft`, the altitude at which the log's descent rate starts to fall (a setting of the altimeter, not a result); the design's own altitude is stored next to it. The descent of a fixture has the split of its flight (`flights.toml`); the numbers were extracted before the model was run on them.

`cd_basis: "manufacturer"` (since 2026-12-10): the fixture's source names the canopy model, and the canopy's maker publishes a drag coefficient and a rated-load chart for it. `cd` is then the maker's and `diameter_m` is the diameter of the circle whose area times that Cd gives the chart's rated drag area (`Cd S = 2 W / (rho v^2)` of a chart row, sea level), not the canopy's nominal size; `cd_note` quotes the chart. Such a canopy is scored. Used for the SkyAngle canopies (b2 Rocketry's chart, <http://www.b2rocketry.com/parachut.htm>: Classic 24 / CERT-3 Drogue Cd 1.16, 0.273 m^2, 0.548 m; CERT-3 XLarge Cd 2.59, 8.83 m^2, 2.083 m) of the Angelfire fixtures and of Toledo's drogue, whose report states the nominal 24 in with the same Cd (kept in `stated_diameter_m` / `stated_cd`; that would be 0.339 m^2). The convention was fixed before any of those descents was flown (`docs/research/descent-preregistration.md`).

Two more things the fifth batch adds. A rate that is the source's own two-point slope carries `rate_basis` and `rate_points` (the two altitude/time points; `window_ft` is the span between them, above the pad) instead of a `descent.py` extraction: three Angelfire flights, whose flyer prints the points but publishes no series. A flight with recovery hardware but no descent log and no descent time has the block under `measured.descent_unlogged`, which no harness reads (`measured.descent` requires `descent_time_s`).

Flights with a logged descent: the seven `.ork` flights, the five HMC Madcow Adventurer flights with an on-board GPS log (the 9 Jun 2022 J825R flight is in a ground-station log with two other rockets and was not extracted), and Wildhorn (telemetry GPS). Not extracted: the six HMC E190 flights (the course page gives no recovery hardware for that airframe), the RASAero II example flights (no log of the descent, and the example files carry no canopy data).
Fifth batch (2026-12-10): six Angelfire flights and Toledo have a scored descent (five Angelfire drogue rates and Toledo's are the six flights of the pre-registered drogue test), the two NC State flights carry their reports' statements only (unscored), and five flights have `measured.descent_unlogged`. See "Fifth batch" below.

## Surface finish and the stored tables

**The validation flies every rocket at the default finish** (`Finish::default`, regular paint, 20 um), `.ork` fixtures included: the headline run of an `.ork` flight is the imported vehicle with every body segment, fin set and tube-fin set at the default (launch-lug bores keep the model's own 60 um), and the design's own finishes (e.g. Custom 60 um) are the extra column, the same one as RASAero II's setting. A fixture's `roughness_in` is the `Surface` setting of RASAero II's file, a program setting and not the rocket's skin (`Smooth (Zero Roughness)`, 0, in 34 of 38 files, including Byrum, Cancer Descending, Ion Drive, Rabia and Torrent; `Smooth Paint`, 6.35 um in RASAero II, with `Turbulence` True in four, including Don't Debate This), so it is flown only as the extra "at the design program's setting" column (`design_setting_ft` of the scorecard rows; every roughness at that value, 0 being a smooth turbulent skin). A fixture states the rocket's real skin with `skin_roughness_in` (inches) only when its source says what the finish was; that one is flown in the headline as `Finish::Custom`. The headline statistics are the default-finish flights, with the at-RASAero's-setting statistics as an extra line. **Known difference:** RASAero II's laminar-to-turbulent transition is not modelled; Bowshock flies the skin fully turbulent, so a smooth setting is a 0 um turbulent skin, not a laminar run.

* `tables/<id>.3d.json`, `tables/<id>.legacy.json`: solved at 60 um (headline). `tables/<id>.3d-file.json`, `tables/<id>.legacy-file.json`: solved at the files' finish; fly them with `FLIGHTVAL_ROUGH_UM=file` (the sensitivity row).
* `FLIGHTVAL_ROUGH_UM=<um>` gives every rocket that roughness; `FLIGHTVAL_SOLVE=1` then writes `<id>.<engine>.json` (`-file` for `file`, `-<tag>` with `FLIGHTVAL_TAG=<tag>`). The legacy engine is `BOWSHOCK_ENGINE=legacy` (an unset one is the 3D engine).
* The printed table has the geometric apogee against the measured; its second table reads every column, RASAero II's included, as a barometric altimeter would (all six measured altitudes are barometric). DESIGN3D items 56 and 75 have both bases and the sensitivity rows.

## Added fixtures (RASAero II examples, second batch)

Eleven more single-stage rockets from the same RASAero II download and comparison page, same format and same licence terms as the first six (above). Altitudes are feet AGL, every
instrument is barometric, so the harnesses convert the model's geometric apogee to what the altimeter reads (the fixture's `site.temperature_f` is the site temperature that
conversion needs). "Peak Mach" is **not measured**: it is RASAero II's own simulated maximum velocity (`rasaero.max_velocity_ft_s`, from the example file) divided by the speed of sound
at the site temperature (the rocket's Mach aloft, where it is colder, is a few percent higher). No flight of this batch has a measured velocity.

| id | peak Mach (RASAero sim) | instrument | measured apogee (ft) | RASAero table (ft) | motor | motor source |
|---|---|---|---|---|---|---|
| `blister` | 0.83 | barometric altimeter | 9,026 | 8,347 | Animal Motor Works K1075GG | `motors/amw-k1075gg.eng` (ThrustCurve.org GG-54-2550) |
| `rabia` | 1.16 | barometric altimeter | 12,745 | 12,777 | Animal Motor Works L1080BB | catalogue (BB-75-3500) |
| `raven` | 1.07 | barometric altimeter | 8,815 | 9,288 | AeroTech J570W | catalogue |
| `ezi-65-j450st` | 0.60 | barometric altimeter | 3,965 | 4,214 | Animal Motor Works J450ST | catalogue (ST-54-1050) |
| `gibb` | 0.55 | barometric altimeter | 3,913 | 4,310 | AeroTech I284W | catalogue |
| `thunder-and-lightning` | 0.55 | barometric altimeter (MissileWorks) | 3,577 | 3,989 | AeroTech I284W | catalogue |
| `caliber-isp-04-team-1` | 0.66 | barometric altimeter (AltAcc) | 3,837 | 3,943 | Cesaroni I205 | catalogue |
| `caliber-isp-04-team-2` | 0.64 | barometric altimeter (AltAcc) | 3,710 | 3,871 | Cesaroni I205 | catalogue |
| `caliber-isp-04-team-3` | 0.64 | barometric altimeter (AltAcc) | 3,964 | 3,871 | Cesaroni I205 | catalogue |
| `caliber-isp-05-columbia` | 0.85 | barometric altimeter (AltAcc) | 5,085 | 4,842 | Cesaroni I285 | catalogue (512I285-15A) |
| `caliber-isp-05-discovery` | 0.81 | barometric altimeter (AltAcc) | 4,930 | 4,831 | Cesaroni I285 | catalogue (512I285-15A) |

The five Caliber Isp flights are one 3.1 in airframe (4 fins, 3 degree rod angle) flown by different student teams: only weight, motor, site and temperature differ, so they test the
flight model's scatter more than its drag. `rabia` is the long-fin-can build of the same rocket as `rabia-short-fin-can` (3 May 2008 against that fixture's 14 June 2008: a different fin can, weight and CG).
Transcription was checked twice: the fixtures are written by a script that reads the `.CDX1` XML, and a second, independent pass compared every number against the raw text of the
`.CDX1` and (for all but the `.CDX1`-only rockets) the `.alx1` file, which stores the same geometry separately: nose length, nose tip radius, diameter, nozzle, fin
root/tip/span/sweep/thickness, fin station, launch weight, site altitude, and the measured apogee in the comments. No mismatch is left.

### Conventions the transcription follows (and the ones that differ from the first six)

* **Fin station.** `te_to_base` = (the file's fin `Location` + the length of any boattail behind the body tube) - the root chord. This is checked on every file with an `.alx1`:
  its `OffsetfromNose` is the root leading edge's distance from the nose tip and equals nose + body + boattail - `te_to_base` - chord exactly. For rockets with a boattail it differs
  from `ion-drive`, whose `te_to_base` is measured from the base of the boattail (documented above): `ion-drive`'s fin should stand 1.5 in further forward. No new fixture of this batch has
  a boattail.
* **Fin can.** The can is the last part of the airframe (RASAero manual Fig. 38), as in `rabia-short-fin-can`: tube, shoulder cone of the file's `ShoulderLength`, straight can wall. When the
  fin root starts further from the base than the can's straight wall is long (Blister by 0.125 in; Kinsel A-601 by 0.5 in) the shoulder cone is moved forward by that much so the fin keeps
  the file's station and the mesher never sees a root across the cone. The airframe length is unchanged.
* **Hexagonal fins** carry `wedge_fraction` = `l_w` / MAC, with `l_w` = 2 `FX1` `FX3` / (`FX1` + `FX3`) (the harmonic mean of the file's leading- and trailing-edge diamond lengths) and
  MAC = 2/3 (`c_r` + `c_t` - `c_r c_t` / (`c_r` + `c_t`)) the fin's mean aerodynamic chord, which is what the model reads: `FinCrossSection::Hexagonal(f)` is a wedge of length `f` MAC at both
  edges (`tau = t / MAC`, wedge half-angle `atan(tau / (2 f))`; `crates/bowshock-sim/src/aero/fin.rs`, and the `.CDX1` exporter, which writes `FX1 = FX3 = f` MAC). Until 2026-12-09 the fixtures
  divided the arithmetic mean (`FX1` + `FX3`) / 2 by the **root** chord (the convention of `ion-drive` and `dont-debate-this`); read against the mean chord that is a wedge `MAC / c_r` = 0.67-0.73 of the
  file's, and at Mach 1.5-3 the model's wave drag exceeded the span integral of the file's own fin by 13-40 % (Kinsel, whose 0.0074 the model's lower bound of 0.01 raised, was 7 % low; FMJ's 14 / 27
  degree wedges 64-71 % high above Mach 2; the table below). Why this is the file's wedge: RASAero II's manual (p. 14, 16-17, Figs. 14-15) defines
  `FX1`/`FX3` as lengths **measured parallel to the body tube** that are **the same along the whole span** (the value at half-span when a real fin's bevels vary), i.e. fixed lengths, not fractions of
  each chord; the wave drag of a wedge depends on its angle `atan(t / (2 l))`, so a fixed length `l` is a fixed `f = l / MAC` in the model, whatever the fin's taper. The wave drag of a thin
  wedge section is proportional to `1/FX1 + 1/FX3` (Ackeret: `Cp = 2 theta / beta` on the leading wedge and on the trailing one), which is why the lengths are averaged harmonically: the
  arithmetic mean under-charges unequal bevels by 1-14 % (Kline-Rogers 0.66 / 0.30 in 14 %, Proteus 6 2 / 1 in and FMJ 1/4 / 1/8 in 11 %, Caliber Isp 7/16 / 1/4 in 7 %). Evidence and the span-integrated
  check (`exact_wedge_wave_drag` over the fin, constant bevel lengths, against the model at one MAC): `docs/research/aero/wedge-convention.md`. Per fixture (lengths in inches; apogee of the
  scorecard's headline run before and after the change, `flight_comparison rasaero`, geometric ft):

  | fixture | `FX1` / `FX3` | MAC | `wedge_fraction` before | after | apogee before | after |
  |---|---|---|---|---|---|---|
  | `kinsel-a601` | 0.125 / 0.125 | 12.377 | 0.007353 (limited to 0.01 by the model's lower bound) | 0.0101 | 45 879 | 45 907 |
  | `kline-rogers-l500` | 0.66 / 0.30 | 7.333 | 0.043636 | 0.05625 | 21 540 | 22 223 |
  | `proteus-6` | 2 / 1 | 7.205 | 0.148515 | 0.185058 | 105 607 | 106 716 |
  | `qu8k` | 0.75 / 0.6 | 15.284 | 0.030682 | 0.043619 | 150 728 | 157 879 |
  | `fmj-balls-005`, `fmj-black-rock-6` | 0.25 / 0.125 | 8.980 | 0.015 | 0.01856 | 36 241, 30 412 | 36 790, 30 776 |
  | `dont-debate-this` | 1 / 1 | 8.237 | 0.083333 | 0.121406 | 63 105 | 65 120 |
  | `ion-drive` | 0.75 / 0.5 | 6.579 | 0.065789 | 0.091205 | 7 956 | 7 956 (peak Mach 0.8) |
  | the five `caliber-isp-*` | 0.4375 / 0.25 | 5.707 | 0.040441 | 0.055751 | unchanged | unchanged (peak Mach 0.65-0.88) |
  | `wildhorn-euroc22` | 0.9843 / 0.9843 (the `.CDX1` is not in the repository: its old value times the root chord) | 8.062 | 0.083338 | 0.1221 | not in that table | |

  Not corrected: the model's wave drag on the planform is `t / MAC` times the section pressure, where the span integral of a constant-thickness fin gives `t` over the planform's mean chord
  `S / b` = (`c_r` + `c_t`) / 2, so the model under-charges the wave drag of a tapered fin by `(c_r + c_t) / (2 MAC)` = 0.93 (Kinsel), 0.75 (Kline-Rogers), 0.91 (Proteus 6), 0.88 (Qu8k),
  0.92 (FMJ), 0.87 (Don't Debate This), 0.88 (Ion Drive), 0.81 (Caliber Isp), 0.85 (Wildhorn) after this change. That is a property of the model, not of the fixture, and is not folded into `wedge_fraction`.
* **Rail guide**: the file's guide (a rail button of that diameter and height; the harnesses fly it as two buttons at 55 % and 85 % of the length). A rocket with only a `LaunchShoeArea`
  has no guide in the fixture (noted in its `notes` where it applies).
* **Motors.** `motor.designation` and `manufacturer` find the catalogue motor by common name prefix and maker. The catalogue holds the same thrust curves as RASAero II's own `rasp.eng` for J570W,
  I205, I285, K1075GG, J450ST and L1080BB (same masses and total impulse to 6 digits); only I284W differs (catalogue 591 Ns, 2.16 s, 0.310 kg propellant; RASAero II 585 Ns, 1.80 s,
  0.314 kg). `blister` names its motor `K1075` and carries `motors/amw-k1075gg.eng` (a copy of the catalogue's GG-54-2550, ThrustCurve.org motor `5f4294d20002310000000165`, user data) because the
  catalogue also holds the CTI-style `2245K1075-P` under `K1075`, and the lookup takes the first match.
* **`confidence`** (new optional key): `high` when the example file has the full geometry, launch weight, CG, site and the motor curve is RASAero II's own; none of the 11 is `low`.
* **New optional keys**: `confidence`, `rasaero.max_velocity_ft_s`, `rasaero.peak_mach_approx`; `measured.max_velocity_ft_s`, `measured.max_mach` (the scorecard reads these) and
  `measured.other_instruments_ft` only appear in `pending/`. The older harness ignores unknown keys.
* **Nose shape `von-karman`** is used by `raven` (Von Karman Ogive in the file) and the scorecard knows it. **The CFD harness (`bowshock-analyze/.../flights.rs`, `nose` match in `vehicle()`) does not,
  so `flight_fixtures_build_and_fly` fails on `raven` until a `"von-karman" => SimNose::VonKarman` arm is added there** (not done here: that file is not part of this change).

### `pending/`: measured flights with geometry, waiting for a motor curve

These six are transcribed and checked the same way (the 6 `.CDX1`, and for four of them the `.alx1`), but their motors are not on ThrustCurve.org (searched by name and manufacturer through
the public API on 2026-12-08; the API's impulse classes stop at O, and none of O10000, L500 (Ace), P4935, P9381 or Q18000 exists there), so the `motor.file` each names does not exist yet and
they sit outside the folder the harnesses read. They are the high-Mach part of the set:

| id | peak Mach | instrument | measured apogee (ft) | motor needed |
|---|---|---|---|---|
| `fmj-balls-005` | 2.25 (RASAero sim) | optical track | 37,981 | Kosdon O10000 |
| `fmj-black-rock-6` | 2.41 (RASAero sim) | optical track | 30,038 | Kosdon O10000 |
| `kline-rogers-l500` | 1.96 (RASAero sim) | optical track | 24,771 | Ace Aeronautics L500 |
| `kinsel-a601` | 1.83 (RASAero sim) | GPS (barometric 42,231 / 40,113, accelerometer 44,924 in `other_instruments_ft`) | 42,771 | Loki P4935 |
| `proteus-6` | 2.94 (measured from the integrated accelerometers; 3201 ft/s) | integrated accelerometer, two ARTS packages averaged | 85,067 | Loki P9381 |
| `qu8k` | 3.30 (RASAero sim; 3753 ft/s) | integrated accelerometer, two accelerometers averaged | 121,478 | DEAP Q18000 |

**Qu8k is a training flight since changelog 26 (a split change: its fixture is corrected from its own record and its coast data are training).** **Qu8k since 2026-12-10** (`docs/research/supersonic-gap.md`, `docs/aero-changelog.md` entry 24): it flies its own motor file, `motors/qu8k-flight-accelerometer.eng`, the thrust reduced from the flight's published
accelerometer record (the builder's R-DAS file; `tools/supersonic-gap/qu8k_reduce.py`), not RASAero II's `Q18000` entry (a BurnSim export with 11 % more impulse than the flight delivered), and it has no rail guide (the
rocket flew from a tower; the example file's guide is not the rocket's). It stays in `pending/` so that the CFD flight harness does not read it, but the scorecard flies it with or without `BOWSHOCK_RASP_ENG`: a `pending/`
fixture whose `motor.file` is in the repository is flown from it. Its `measured.peak_velocity_unscored` says why its peak speed (3 200 ft/s, the builder's report) is not scored, and `measured.apogee_offset_removed_ft`
is the apogee the same record gives once its 0.08 g offset is removed (an inference; the scored apogee is the published one). The table and the paragraph below describe the other five (and Qu8k as it was).

RASAero II's `rasp.eng` (in the free download, `~/Documents/RASAero II/rasp.eng`) does hold curves for all of them (headers `O10000 98 1651 0 11.34 16.840 Hist`, `L500 54 1016 0 1.53638 2.61184 Hist`,
`P4935 152 1829 0 30.0105 51.9196 LR-EX`, `P9381 152 2362 0 34.641 57.368 LR-EX`, `Q18000 203 2438 0 72.515 115.696 DEAP-EX`). They are Rogers' own entries, some derived by him ("EX" and "Hist"), with no
stated licence or source, so they were **not** copied. To enable the flights: decide whether those curves may be used, copy each block to the `motors/<name>.eng` named in the fixture's `motor.file`, and move the
fixture up a folder. `proteus-6` and `qu8k` have nozzle exit diameters (4.8 and 6 in) the app's motor files do not carry (see the note on `nozzle_diameter_in` above); the Qu8k boattail (1.1 in, 8.375 to 6.7 in)
is taken to sit behind the fin can, as the file gives it the can's `Location`, an assumption no `.alx1` backs (there is none). The apogees of the two accelerometer flights are integrated quantities, not tracked
positions: weigh them accordingly.

### Skipped, with the reason

* **AeroPac 104K two-stage** (`AeroPac104KStageOne&Two-2.CDX1`; GPS 104,659 ft, Mach about 3): two stages, and the schema has no stage. Extending it cleanly needs the harness to fly a booster and a sustainer
  (separation, a stage ignition delay, a per-stage launch weight and CG, two nozzles): adding it to the single-stage format would make the old harness fly the sustainer alone against a 104k ft measurement without an error.
  The data to write it from, so the next person does not have to re-read the file: sustainer nose 15 in von Karman, 3.08 in; tube 48 in + 5.5 in boattail to 3.07 in; 3 hexagonal fins 7 x 2.5 in
  (tip 1.75, sweep 3.75, 0.125 thick, location 7); booster 62 in long, 4.05 in (inside 3.08, 1.75 in shoulder), 3 hexagonal fins 11.375 x 3.5 (tip 3, sweep 9.875, 0.1875 thick, location 15.375); sustainer nozzle 1.23 in, booster nozzle
  1.75 in; sustainer launch weight 22.79 lb, CG 37.9 in, ignition delay 6 s; booster launch weight 61 lb, CG 77.5 in (it is not stated whether the 61 lb includes the sustainer); site 3750 ft, 80 F,
  rod 12 ft at 7.64 degrees (tuned to the 17.1 mile downrange, Note 3, so the rod angle is a fit, not a measurement); surface "Rough Camouflage Paint", turbulence on; motors N1048 (AT) and M685W-Proto (AT): the catalogue has an
  AeroTech M685W, not the prototype.
* **MESOS 293K** (O4374 + M787, GPS 293,488 ft, Mach 4.18 measured, two-stage) and **ThreeCarbYen 2018** (three stages, GPS 175,000 ft extrapolated): no `.CDX1`; MESOS's geometry is only in the PDF's screenshots, and the
  motors (KIP-EX, DEAP) are not on ThrustCurve.org. Above the 3.5 Mach target of this set besides.
* **McGarvey** (`McGarvey.alx1`, J350W-L, 4,246 ft) and **Hubbub** (`Hubbub.alx1`, L1080BB, 10,750 ft): only an `.alx1` exists. McGarvey's J350W-L is not on ThrustCurve.org (the catalogue's J350W is a 700 Ns curve; RASAero II's
  J350W-L is 652 Ns); Hubbub's `.alx1` puts the fin leading edge 88 in from the nose tip in a 114 in airframe with an 8.25 in fin can, which does not fit, so the fin station is uncertain.
* **LOC/Laser 2.1 (J125, 15,818 and 13,219 ft) and EZI-65 Hist (J100 5,671 ft, J125 8,068 ft)**: 1988-89 optical-track flights on single-use "Historical" motors (J100, J125 `Hist` in `rasp.eng`, no CG in the files (`CGLoc` 0)
  and no usable thrust curve on ThrustCurve.org). Skipped.
* **`Violent Agreement`, `ThreeCarbYen`, `Our Project R`, `Proteus 6.5`**: in the comparison table only, no example file.
* **`CalIsp`**: all five were added.

## Candidates needing the owner's input (not added)

These are the owner's own flights; which design flew is not recorded, so no fixture was written. For each, what is needed:

* **Blue Raven pair, 2024-10-05** (`~/Downloads/old/BlRv_SN1312*` and `BlRv_SN1313*`, high- and low-rate CSVs and a summary each): SN1312 reads 2767 ft, 493 ft/s (Mach 0.44), burnout 2.8 s, tilt 13 degrees, 93.7 F;
  SN1313 reads 3543 ft, 495 ft/s, tilt 13.8 degrees. They are the booster and main computers of one flight (`~/Desktop/Backup/*Blue Raven*.png` suggest two-stage), but the two altitudes
  differ by 776 ft and neither is known to be the sustainer's. Needed: which `.ork` / `.bowshock` revision flew (Rev 2 or Rev 4 of the Spaceport subscale, or another), the motor(s) and stage timing as flown, the launch
  mass, the pad altitude and temperature, and which computer rode in which stage. It is also a two-stage flight, which the schema cannot express yet.
* **`~/Desktop/Matt flight.csv`** (20 Hz, Altitude/Pressure/Temperature, 2024-04-06; pad 33.9 C, 1013 mbar, burn 2.8 s): the barometer reads 1259 m at 2.4 s then settles to a 690 m apogee (a transonic pressure artifact),
  so it is a transonic baro-recovery case. Probably the HYPERLOC-L2 rocket (`~/Downloads/HYPERLOC-L2.ork`), unconfirmed. Needed: the design that flew, the motor, the launch mass, the site altitude.
* **`~/Desktop/Cool Data(1).csv`** (same format; burn 1.5 s, apogee about 455 m, pad 24.4 C): rocket not stated. Needed: the design, motor and launch mass.
* Not usable: `~/Desktop/Projects/Astrologix-tools/2023-11-25-serial-9934-flight-0002.csv` (Altus Metrum TeleMetrum, max height 5740 m and 2311 m/s are impossible, so the log is suspect), `FLIGHT01.csv`/`output2.csv`
  (bench logger data, altitude max 7472 m, not a flight), the 2023-03-05 camera/gyro folder (no altitude, no design).

## Licences of the added fixtures

* The numbers (dimensions, weights, positions, site conditions, the measured and predicted apogees) are facts transcribed from the free RASAero II download's example files and C. E. Rogers' comparison page, cited in every
  fixture's `source`, as for the first six; the files themselves, the page and RASAero II's code, constants and `rasp.eng` are not redistributed (`pending/` does not copy `rasp.eng`; `motors/amw-k1075gg.eng` comes from ThrustCurve.org's
  public data, through the bundled catalogue, with the credit and terms of `bowshock-motors`). The designs and flights belong to their builders (Ray Kinsel, Dave Rose, David Cooper, Brad McGarvey, the USAF TPS and Cal Poly Pomona student teams, ...).
* `ork/`: see `ork/README.md` (MIT-licensed public repositories, each file's licence recorded there).
* Third batch: the EPFL data repository (<https://github.com/M0WW0M/European-FlightData>) is GPL-3.0 and the Harvey Mudd College course pages and the DOFPro mirror state no licence. Nothing of either is copied: no `.ork`, `.CDX1`, log or image is in this repository, only the numbers (dimensions, masses, site conditions, apogees and speeds, which are facts) transcribed into our own JSON, each with its source URL. The designs and flights belong to the EPFL Rocket Team and to the Harvey Mudd students and Prof. Spjut. If either owner objects, delete the `wildhorn-euroc22` or `hmc-*` fixtures and their ids in `flights.toml`.
* Fourth batch: the Harvey Mudd course page as above (no licence stated; numbers only). Weather values that are not measurements (the wind of the four 2022 Adventurer fixtures, the temperature and wind of the pending H148R fixture, and the temperature cross-checks quoted in `temperature_source`) are from the Open-Meteo historical weather API (<https://open-meteo.com/>, data licensed CC BY 4.0), which serves ERA5: "Hersbach, H. et al. (2023): ERA5 hourly data on single levels from 1940 to present. Copernicus Climate Change Service (C3S) Climate Data Store, DOI 10.24381/cds.adbb2d47"; generated using Copernicus Climate Change Service information.

## Third batch: flights with logs from outside the RASAero examples (Mach 0.8-1.6)

Nine more single-stage flights whose design is public and whose apogee comes from a logged flight computer; sources, licences and every deviation are in each fixture's `source` and `notes`. Altitudes
are feet above the pad. Peak Mach here **is measured** (the flight computer's own speed channel; the Mach number is computed from it with the ground temperature and a 6.5 K/km lapse), so `measured.max_velocity_ft_s` and
`measured.max_mach` were filled for all nine (the six `hmc-e190-*` fixtures no longer have them: see the correction below) (the scorecard compares them). Both airframes below are scored on a barometric apogee where the instrument is barometric (the harness converts the model's geometric apogee to what the
altimeter reads; the data string says so), on GPS where a good GPS log exists (`hmc-adventurer-*`).

| id | motor (catalogue) | peak Mach (measured) | instrument | apogee (ft AGL) | confidence | split |
|---|---|---|---|---|---|---|
| `wildhorn-euroc22` | Cesaroni N1560 | 1.61 (AltiMAX speed channel; team states 1.6, its own sim 1.47) | barometric (AltiMAX) | 31,323 | medium | training |
| `hmc-e190-j510w` | AeroTech J510W | - (accelerometer integral removed, see below) | barometric (Raven) | 13,821 | medium | training |
| `hmc-e190-j825r` | AeroTech J825R | - (accelerometer integral removed, see below) | barometric (Raven) | 11,433 | medium | training |
| `hmc-e190-j570w` | AeroTech J570W | - (accelerometer integral removed, see below) | barometric (Raven) | 11,057 | medium | training |
| `hmc-e190-j354` | Cesaroni J354 | - (accelerometer integral removed, see below) | barometric (Raven) | 10,560 | medium | training |
| `hmc-e190-j500g` | AeroTech J500G | - (accelerometer integral removed, see below) | barometric (Raven) | 9,279 | medium | training |
| `hmc-e190-j150` | Cesaroni J150 | - (accelerometer integral removed, see below) | barometric (Raven) | 11,190 | medium | training |
| `hmc-adventurer-j510w` | AeroTech J510W | 1.06 | GPS | 10,668 | medium | training |
| `hmc-adventurer-j530` | Cesaroni J530 | 1.01 | GPS | 9,059 | medium | training |

Sources: EPFL Rocket Team Wildhorn, EuRoC 2022 (<https://github.com/M0WW0M/European-FlightData>, GPL-3.0: only numbers are used); Harvey Mudd College E178 course (R. E. Spjut), <https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html>
(no licence stated: facts only; the course's OpenRocket files are read for the dimensions and not redistributed). Boattails: Wildhorn (2.72 in, 4.15 to 3.62 in) and the Adventurer (1.5 in tail cone). No flare was found with a log.
All motors are in the bundled catalogue (no `motors/` file, no `BOWSHOCK_RASP_ENG`).

**What the new fixtures add to the schema** (the older keys are as above; the harnesses ignore what they do not read): `rail_guide: null` (HMC: no button in the design file); `measured.max_velocity_ft_s`, `max_mach`, `peak_mach_method` (read by the scorecard);
`measured.other_instruments_ft` (the cross-checks); `confidence` (`high`/`medium`/`low`); `rasaero: {table_ft: 0, file_ft: 0, none: ...}` for flights without a RASAero II run (the older CFD harness's struct requires the two numbers; they are placeholders, and
`table_ft` 0 prints as 0 in the scorecard's RASAero column); Wildhorn's `rasaero.file_ft` is the team's own post-flight RASAero II run. **Two harness needs, not edited here:** the CFD harness `vehicle()` has no `elliptical` nose arm (`wildhorn-euroc22` uses it: see below) and
`rasaero` should become optional in its `Fixture`.

**Approximations, by fixture** (each is in the `notes` too):
* `wildhorn-euroc22`: the 20.9 in nose is a power-law 0.5 shape, which the five nose shapes of the harness cannot express; `elliptical` is the one the app's own model-to-sim bridge picks for it (parabolic is as near within 0.01 % of the profile error), so its nose drag is approximate. The file's tiny steps are merged
  (a 0.0787 in cone, a 55.87 in tube). The `.CDX1` fin is 0.315 in thick with 0.98 in wedges and the `.ork` a 3 mm airfoil; the `.CDX1` is used. The launch conditions (a 1 m rod at 5 degrees, 10 mph wind) are the `.CDX1`'s assumptions; the mass (26.8 kg) is the file's and agrees with the logged boost
  acceleration to a few percent, the team's pre-event 24 kg does not. The file is "the one closest to the actual apogee" (the repository's note), so it may have been revised after the flight. The telemetry GPS apogee is 3.9 % higher than the AltiMAX.
  **Correction, 2026-12-10:** the bridge's rule (`nose_shape` in `crates/bowshock-sim/src/from_model.rs`, least squared radius error at 31 stations) gives `von-karman` for a power series with n = 0.5 (0.046 R rms; tangent ogive 0.069 R, elliptical and parabolic 0.130 R, conical 0.185 R), not `elliptical`: the old sentence recorded the elliptical / parabolic tie, which is the fourth place. The fixture now flies `von-karman` and keeps the true shape in `nose.source_shape` / `nose.power`; `toledo-astraeus-2026-vdf` (the same nose family) follows the same rule. The before and after of this training flight is in `docs/aero-changelog.md`.
* `hmc-e190-*` **(corrected 2026-12-08)**: the first version of these six fixtures stored the *last Raven baro sample before the Featherweight CSV changes its column order* (row 387, about 19 s after liftoff) as the apogee, 5.3-7.3 % below the real one. The CSV's later rows are (value, flag, time) instead of (time, value, flag) for the same columns; read in full, the baro altitude peaks at 13,821 / 9,279 / 10,560 / 11,433 / 11,057 / 11,190 ft AGL (J510W / J500G / J354 / J825R / J570W / J150) at 26.5 / 22.2 / 23.3 / 23.5 / 24.4 / 25.7 s after liftoff, and those are now the fixtures' `apogee_ft` and `time_to_apogee_s`. The peak speeds first stored (1306 ... 880 ft/s, Mach 0.79-1.14) were the Raven's accelerometer integral; it falls 33-40 % below the baro-derived coast velocity at 12-16 s and is removed. The Adventurer fixtures are GPS-based and their Raven baro maxima (10,490 / 8,959 ft) agree with the stored `other_instruments_ft`; they are not affected. All six are one airframe (1.602 in, 67.3 in, Von Karman nose, three 0.062 in square fins). The launch weight is the table's measured 1081.5 g (no motor) plus the catalogue motor's total mass; whether a reloadable motor's case is inside the 1081.5 g is not stated (up to 5 % of the mass). Rail length and wind are the table's or assumed. The on-board GPS maxima (where
  parseable) disagree with the Raven baro by -4 % to +21 % and fall 10-30 s after the baro apogee (offset time axes), so the baro is the reference and the GPS only a weak check; the table's 65 F for the J150 flight is 13 F above the 52 F of the flight seven minutes earlier.
* `hmc-adventurer-*`: the file's freeform fin is flown as the trapezoid of the same root, tip chord, area and leading-edge angle; the 1.5 in ogive tail cone is a cone; the HMC page says both flights "weathercocked a fair amount", which a vertical-flight model cannot reproduce.

### Split of the third batch (decided before any of these flights was flown, and without looking at any prediction)

Rule: a rocket is never split across the two sides. Airframes are taken in order of decreasing peak Mach (the logged one) and each goes whole to the side with fewer flights (the six first fixtures and `rabia` count as seven training flights), a tie going to training; `confidence: low` would have forced training (none is low).
Wildhorn (1.61): sealed 0 against training 7, so sealed. The HMC E190 airframe (1.14, six flights): sealed 1 against 7, so sealed (7). The HMC Adventurer (1.06, two flights): 7 against 7, so training. The ids are in `crates/bowshock-sim/tests/data/validation/flights.toml` (`training`, `sealed`).
**Update, 2026-12-08:** the sealed flights (Wildhorn and the six E190 flights) were flown once by `scorecard --sealed` at commit 53c9fa6 (`sealed-log.json`; the evaluation is at the end of `docs/aero-changelog.md`). The sealed set is spent: with the owner's approval the seven flights are **training** from this change on (`flights.toml`). The six sealed registry configurations are unchanged.
The 11 RASAero-example fixtures and the 7 `ork/` flights of the earlier batches were already flown in normal runs: they stay holdout (they cannot be sealed any more). The sealed set therefore has a supersonic flight with a boattail (Wildhorn) and a transonic airframe with six motors; training gets the transonic boattail airframe.

### Rejected in this round, with the reason

* **Violent Agreement (Adamson, CTI I216; Mach 1.49 from the accelerometer, a 0.4 in boattail, 18,495 ft; RASAero page `comp-flight-ViolentAgreement.htm`)**: the geometry and CG are readable from the page's input screen (Von Karman 9.5 in, 1.6 in x 17 in, boattail 0.4 in to 1.4 in, three biconvex fins 3.7 x 0.8 x 1.53 in, sweep 2.7, 0.07 thick, leading edge at 22.8 in, CG 16.4 in, 2.83 lb) but the launch site altitude and temperature are not stated anywhere. It also carries a measured power-off CD curve to Mach 1.5 (`fc-ViolentAgreement_4.jpg`), a better aerodynamic test than the apogee. Add it when the site is known. Its sustainer sibling (J530, "Mach 2.44") has an impossible published mass. **Update, 2026-12-09:** the power-off CD curve is now in the registry as the `CD0` configuration `violent-agreement-i216-coast` (the sustainer as reference rows); the apogee is still not a fixture, for the reason above.
* **Adamson's 38 mm J record rocket (Loki J1026CT, Mach 2.66 measured, > 24,700 ft)**: the OpenRocket file and the Blue Raven logs are attachments of a Rocketry Forum thread that need a login; the post text gives only length, nose and masses. Needs someone with a forum login to fetch the `.ork` and CSVs. Earlier flights of the same family had broken or fluttering fins.
* **thrustMIT Vayuvega (IREC 2025, O5500X-PS, boattail, 29,432 ft barometric, predicted Mach 1.64-1.71)**: the fin station, a 210 mm length gap and the part masses are not in the report; the Mach number is the team's simulation, with no log public.
* **UND IREC 2025 "FKYWKY" (O5500X-PS, a 28 in boattail, 21,377 ft)**: a RASAero II file exists (Apache-2.0 repository) but the published apogee is 13 % below the file's, no log is public, the instrument is not stated and the file's site altitude is not the competition's; no information on what happened in flight.
* **Illinois Space Society Intrepid III (IREC 2023, 27,309 ft, Mach about 1.7)**: the file's N2540 does not fit the log's liftoff acceleration (an N2900 does) and the team's air-brake controller may have flown on it. **Stanford Heart of Steel (IREC 2017, 30,411 ft, Mach 1.8 claimed)**: seven runs in one `.CDX1` committed before the flight, none identified as the flown one. **PSAS LV2c (N2000W, 15,699 ft, Mach 1.10) and Launch 14**: roll-control canards with a reported flutter/reversal near Mach 1, and a corrupt speed log with an undecided motor configuration.
* **EPFL Wildhorn's siblings, USYD Bluewren (N3301, 29,933 ft, Mach about 1.7), RIT OTIS (M6000ST, 8,587 ft), MSU/UTEP/Chula IREC 30k flights**: apogee and motor are public but the fin/nose geometry is only in reports that were not found or not downloadable (Bluewren) or all-rights-reserved ESRA reports that were not fetched.
* **Texas A&M 2025, kjhambrick LPV2 (H250G, Mach 1.15), Chuck Mund F67**: second-hand or login-gated data, no checked geometry.
* **EuRoC 2023 CATS data (GPL-3.0), AerospaceNU, Swamp Launch, osu-bsli, NJIT, Duke**: logs only, no design. **CUSF Avior, MIT Zephyrus/Aurora**: scratch-built motors not in the catalogue or the local RASP file. **The RASAero `McGarvey`, `Hubbub`, `LOC2P1-*`, `EZI65Hist-*` `.alx1` files** (local RASP file has their motors): no CG in the file (`CGLoc` 0) or a fin station that does not fit the airframe (Hubbub's fin offset puts the trailing edge 17.75 in ahead of the base).

## Fourth batch (2026-12-09): the remaining flights of the Harvey Mudd course page

Six more flights from <https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html> (same page, same terms as the third batch: no licence stated, facts only, no log or design file copied), on the two airframes already in the folder. Five are flown; the sixth is in `pending/`. Altitudes are feet above the pad.

| id | date, motor (catalogue) | launch temperature | peak speed (measured) | instrument | apogee (ft AGL) | confidence | split |
|---|---|---|---|---|---|---|---|
| `hmc-e190-j394` | 7 Oct 2017, Cesaroni J394 | 66 F (course table, no time given; about 75 F at the launch hour by reanalysis) | - (no accelerometer integral closes) | barometric (Raven) | 12,040 | medium | training |
| `hmc-adventurer-2022-j825r` | 9 Jun 2022, AeroTech J825R | 88 F (on-board thermistor) | 1,094 ft/s, Mach 0.96 | GPS (ground log) | 8,989 | medium | training |
| `hmc-adventurer-2022-j570w` | 10 Jun 2022, AeroTech J570W | 78 F (on-board thermistor) | 1,002 ft/s, Mach 0.89 | GPS (on board) | 9,359 | medium | training |
| `hmc-adventurer-2022-j530-a` | 10 Jun 2022, Cesaroni J530 | 94 F (on-board thermistor) | 1,166 ft/s, Mach 1.02 | GPS (on board) | 10,601 | medium | training |
| `hmc-adventurer-2022-j530-b` | 11 Jun 2022, Cesaroni J530 | 89 F (on-board thermistor) | 1,125 ft/s, Mach 0.98 | GPS (on board) | 10,033 (arced: a vertical model reads about 3 % above it) | medium | training |
| `pending/hmc-e190-h148r` | 1 Jul 2017, AeroTech H148R | 88 F (reanalysis: the table is blank) | not stored (see below) | barometric (Raven) | 2,096 | low | none: launch mass not known |

**Expected biases, written down before the flights are flown.**
* `hmc-adventurer-2022-j570w`: the bundled J570W curve is flown as 1033.8 N s (the harnesses put (0, 0) in front of its first point at 0.039 s, 1149.8 N), 6 % above the 973.1 N s ThrustCurve lists for it; the flight's own boost speed is 6-9 % below what that impulse gives on the stated mass. Most of this flight's error will be the motor file (`byrum`, `raven` and `hmc-e190-j570w` fly the same file). **Update 2026-12-09:** that is what the flight logs showed (impulse over mass 0.91 of the file's on this flight, 0.96-0.99 on the airframe's other motors), and the harness now flies the file at the certified 973.1 N s; the fixture's error went from +8.8 % to +2.3 %.
* `hmc-adventurer-2022-j530-b`: the flight arced (1.1 km downrange at apogee with 130 ft/s of horizontal speed, 260 ft of height as v^2/2g): about +3 % for a vertical-flight model.
* The three J530 fixtures of this airframe (`hmc-adventurer-j530` of 2021 and the two of 2022) have the same geometry, launch weight, CG and motor and differ only in the day (71 / 94 / 89 F); their measured GPS apogees are 9,059 / 10,601 / 10,033 ft, a 17 % spread (the 2021 flight "weathercocked a fair amount", the 11 June one arced). Their three errors measure that scatter as much as the model.

**How the logs were read.**
* **Raven CSV (E190).** Each channel is three columns (time, value, flag) with its own sample rate, and **a channel that has run out is written as two empty fields, not three**, so every column to its right moves one place to the left from that row on (the course page itself says to replace two commas with three before opening the file in a spreadsheet). The first channel to end is the Raven's own velocity (at 18.4 s for J394: row 369; row 185 for H148R; row 386-387 for the 2017 flights of the third batch, which is where the first builder of those fixtures stopped). The description in the third-batch note above ("(value, flag, time)") is that shift seen from one column. The new fixtures were read with a per-channel parser (three fields for a live channel, two for an exhausted one) and every channel in full: 89,240 accelerometer and 4,462 barometer samples to 223 s for J394, 27,620 and 1,381 to 69 s for H148R. The same parser gives the third batch's J150 apogee (11,189.5 ft), so the two readings agree.
* **AIM XTRA / BASE CSV (E190).** Column groups each start with their own `time` column; read per group.
* **Teensy logger text (Adventurer 2022).** Tagged records (`ICM` 16 g IMU, `LIS` high-g accelerometer, `MS5` barometer, `ADC` the two external thermistors), 0.25 to 0.36 million records per sensor, read in full. The high-g sensor's zero offset (-0.43 to -0.58 g) is taken from the pad.
* **Featherweight GPS** (`.xlsx` exports): altitude in feet MSL, 10 Hz on board, 1 Hz in the ground-station log; rows sorted by time (the files are not).

**Launch temperature, per flight** (`site.temperature_f`, with `site.temperature_source`).
* J394: 66 F from the course table, the only measurement. The table gives no time for it; the launch was at 17:35 UTC, where the ERA5 reanalysis for the site is about 75 F (66.0 F at 16:00, 72.4 F at 17:00, 77.2 F at 18:00; its surface pressure matches the pad's within 0.3 hPa). The table value looks like a reading taken an hour and a half before the flight. The effect on the as-read apogee is under 1 %.
* The four 2022 flights: the table is blank. The fixtures use the lower of the two calibrated external thermistors over the 30 s before liftoff (the page: "The thermistors had been calibrated so the temperatures should be quite accurate"); the reanalysis for the place and hour agrees within 2 F on all four.
* H148R (pending): no ambient measurement at all (the avionics bay read 106-111 F); its 88 F is the reanalysis value, good to about +-9 F, and is marked as not measured.

**Checks on the data alone** (no flight was simulated):
* Adventurer 2022: the accelerometer integrated to zero speed gives the apogee without any mass or drag: 9,104 / 9,464 / 10,578 / 10,390 ft against the GPS 8,989 / 9,359 / 10,601 / 10,033 ft (+1.3 / +1.1 / -0.2 / +3.6 %; an independent implementation of the same integral differs from this one by 1-3 % on each flight, so read these as "within a few percent"), and the barometer (8,402 / 8,736 / 9,866 / 9,393 ft, standard-atmosphere heights on 78-94 F days) is 6-7 % below the GPS, as a hot day makes it. The boost speed agrees with the catalogue impulse on the stated mass within 2 % (J825R, both J530) and 6-9 % (J570W, see above).
* E190 J394: three barometers agree (12,040 / 12,070 / 12,051 ft), the GPS reads 11,845 ft. **The site is not Lucerne Dry Lake**: the GPS puts the pad at 35.3477 N 117.8088 W, 627.6 m (the FAR site near Mojave), 770 ft lower than the pad of the third batch's E190 flights.
* What the J394 flight can and cannot say about the two 9 Dec 2017 flights (J570W and J150, the airframe's two large errors, flown seven minutes apart at 52 F): it is a seventh flight of the airframe on another day and site. At 66-75 F it sits at the low edge of the four warm flights (75-97 F), not between the two groups; if it scores like the warm flights, that supports a day- or cold-specific cause for the December pair, but it does not separate "cold" from "that day".

**Mass, CG and motor checks of the fixtures** (the only checks run): launch weight = the table's dry mass + the catalogue motor's total mass; CG = the mass-weighted mean of the table's dry CG and the motor at the base (the rule of the third batch; the two J530 fixtures reproduce `hmc-adventurer-j530` exactly: 6.6513 lb, 42.923 in). All motors are in the bundled catalogue (970J394-13A, J825R, J570W, 1115J530-15A; H148R for the pending one).

### `pending/hmc-e190-h148r`: launch mass not known

The first flight of the E190 airframe (1 Jul 2017, AeroTech H148R, 2,096 ft barometric at 12.1 s; the pad pressure and the date put it on the FAR site of the J394 flight). The only stated mass is the course table's 1081.5 g without motor, which with the catalogue H148R gives 1.391 kg. The flight's own logs do not support it: the AIM XTRA specific-force integral over the burn is 131 m/s and the bundled H148R delivers 215 N s with 0.148 kg of propellant, so the launch mass was **1.63-1.70 kg, 17-22 % more**; the Raven ran from an 8.26 V battery here against 3.9-4.1 V on every later flight (a different avionics fit); and the course's own simulation table has 2,848 ft for this motor at the table mass against the 2,096 ft flown. Flown at the table mass the fixture would put a mass error of +35 to +50 % in apogee into the flight statistics, so it is not flown: `launch_weight_lb` and `cg_in` are `null` (the scorecard skips a fixture without them, also when the `pending/` folder is flown from a local RASP file), the table values are kept under `table_mass`, and the id is in no list of `flights.toml`. No peak speed is stored either: the accelerometer integral carried to zero speed gives 2,005 ft of geometric height against about 2,260 ft (the barometric 2,111 ft is a pressure altitude on an 88 F day), 11 % short, so the 379 ft/s it gives at burnout is probably about 5 % low. To enable the fixture: a weighed launch mass and CG for that day, then move the file up a folder and list it as training (the airframe is training).

### Split of the fourth batch (decided before any of these flights was flown, and without looking at any prediction)

**A rocket is never split across the two sides** (the rule of the third batch). Both airframes are training, so all five flown fixtures of this batch are **training**: `hmc-e190-j394` and the four `hmc-adventurer-2022-*`. The ids are in `crates/bowshock-sim/tests/data/validation/flights.toml`; its `sealed` list is empty.

Two of the four Adventurer fixtures (`-j530-a`, `-j530-b`) have exactly the geometry, launch weight, CG and motor of the training fixture `hmc-adventurer-j530`; a seal on them would have been void. Of this batch only the registry folder `tmx2774-aft-fin-planforms` is sealed (`docs/validation.md`, "Batch of 2026-12-09").

### Not obtained in this round

* The Raven log of the 9 Jun 2022 Adventurer flight (only the binary `.FIPa` is on the page) and that flight's on-board GPS file (missing, as the page says): its apogee is the ground-station GPS log.
* Ambient temperature, humidity and wind for the five flights the table leaves blank (wind in the fixtures is the reanalysis value and is marked so), and the time of the J394 table entry.
* The H148R flight's launch mass and site (the site is inferred from the pad pressure).
* A peak speed for the J394 flight (the AIM XTRA integral ends 14 % below the barometric apogee, the Raven's 28 % below) and for the H148R flight (11 % below the geometric apogee).

## Fifth batch (2026-12-10): 14 flights with a recorded flown mass

Collected to enlarge the set of flights whose launch mass was recorded for the flight (13 `launch_weight`, 1 `dry_weighed`; no `design_file` flight was added). Altitudes are feet above the pad. Every fixture's `notes`, `source`, `confidence_reason` and `site.*_source` carry the page, table or log each number comes from; weather that is not a record of the flight is ERA5 reanalysis (Open-Meteo, CC BY 4.0) and is marked as not measured.

| id | rocket, motor, date, site | apogee (ft AGL), scored on | peak Mach | mass provenance (what the source says) | confidence, main doubts |
|---|---|---|---|---|---|
| `vk-angelfire-2005-l1060gg` | Vern Knowles "Angelfire" (5.15 in x 132.25 in, 3 fins), AMW L1060GG, 30 Jul 2005, Brothers OR | 3,367 ARTS barometer (RRC2 pair 3,816 / 3,658) | 0.38 (ARTS, unscored) | `launch_weight`: log book "40.7 lbs" | low: three on-board altitudes 13 % apart, no GPS, weather from reanalysis |
| `vk-angelfire-2005-m1939w` | same, AeroTech M1939W, 24 Sep 2005, Black Rock NV | 14,830 ARTS barometer (RRC2 15,198 / 15,461) | 0.89 (ARTS, unscored) | `launch_weight`: log book "53 lbs" (flown); the flight's data sheet says "LO weight: 52 lbs" | medium: two weight records 1 lb apart, no GPS apogee, rail angle "slight" and unrecorded |
| `vk-angelfire-2005-m1315w` | same, AeroTech M1315W, 15 Oct 2005, Swan Falls ID | 8,108 ARTS barometer (RRC2 8,549 / 8,892; accelerometer 9,484) | 0.63 (ARTS, unscored) | `launch_weight`: log book "44.5 lbs" | low: altitudes 8,108-9,484 ft, weathercocked, reanalysis wind 11-16 mph |
| `vk-angelfire-2006-m1419w` | same, AeroTech M1419W, 28 May 2006, Mansfield WA | 10,021 GPS | 0.71 (GPS) | `launch_weight`: data sheet "LO weight: 48 lbs" | medium: apogee 1.0 km downrange with 54 m/s horizontal speed, GPS log has gaps in the boost |
| `vk-angelfire-2006-l952w` | same, AeroTech L952W, 18 Jun 2006, Brothers OR | 5,338 GPS | 0.47 (GPS) | `launch_weight`: data sheet "LO weight: 47 lbs" | medium: left the rail about 13 degrees off vertical (rail angle unrecorded) |
| `vk-angelfire-2007-m1419w-a` | same, AeroTech M1419W, 16 Jun 2007, Brothers OR | 10,327 GPS | 0.72 (GPS) | `launch_weight`: log book "51#14oz" | medium: flight path 11 degrees off vertical at burnout, fins repaired before this flight |
| `vk-angelfire-2007-m1419w-b` | same, AeroTech M1419W, 13 Jul 2007, LDRS 26, Jean NV | 10,328 GPS | 0.69 (GPS) | `launch_weight`: data sheet "LO weight: 51.9 lbs" | medium: the weight equals the 16 June figure, possibly carried over; 90 F |
| `vk-angelfire-2008-m2500gg` | same, AMW M2500GG, 31 May 2008, Swan Falls ID | 10,432 GPS | 0.81 (GPS) | `launch_weight`: log book "Weighed 52.5#" | medium: weighed, full 5 Hz GPS, near-vertical; weather from reanalysis; GPS boost speed 10 % below the catalogue curve on the weighed mass |
| `vk-wildfire-2002-m1315w` | Vern Knowles "Wildfire" (5.5 in x 110.75 in, 3 fins, video payload), AeroTech M1315W, 28 Sep 2002, Black Rock NV | 8,940 GPS (RRC2 8,803 / 8,921) | not measured | `launch_weight`: log book "44.8lbs w/motor and video transmitter" | medium: fin edges not stated (flown `square`), open camera hole near the nose, the weight equals the flyer's RockSim liftoff weight |
| `bdale-goblin10-2008-m1297w` | Bdale Garbee "Goblin 10" (10.4 in x 64.6 in, 4 fins, NAR L3 flight), AeroTech M1297W, 15 Nov 2008, Hudson Ranch CO | 5,951 two barometers (5,953 / 5,949) | 0.9 (barometric derivative, unscored) | `dry_weighed`: "The rocket weighed 25.2 pounds prepared for launch without the motor. The motor weighed about 10.25 pounds" | medium: temperature is the flyer's simulation setting; a short, fat airframe unlike the rest of the set |
| `bdale-arcas-airfest-2023` | Bdale Garbee "Altus ARCAS" (4.52 in, Von Karman nose, boat tail, 4 fins), rebuilt Cesaroni N3301, 2 Sep 2023, Argonia KS | 36,555 as stated; sensor not named (barometric assumed) | "2.2+" as stated (unscored) | `launch_weight`: "The airframe was 49 lb 13 oz on the rail" | low: one stated apogee, no log; the reload was rebuilt with 303 g of propellant lost (our derived `.eng`); CG summed by hand from the design file's parts; weather from reanalysis. The only supersonic flight found with a weighed pad mass |
| `toledo-astraeus-2026-vdf` | Univ. of Toledo "Astraeus" (5.5 in x 107.2 in, 4 fins, NASA SL 2026 VDF), AeroTech L1256WS, 28 Feb 2026, Tripoli Mid Ohio | 5,327 RRC3+ barometer (second 5,314; GPS 5,357), logs read | 0.55 (barometric derivative, unscored) | `launch_weight`: FRR Table 32, lift-off mass 40.9 lb and CG 63 in marked "Measurement" | medium: power-series nose flown as `von-karman` (the bridge's rule), five-sided fin as a trapezoid, 50 F is a forecast (reanalysis 58 F) |
| `ncsu-tacholycos-2018-vdf` | NC State "Tacho Lycos" 2018 (7.5 in x 111.5 in, 4 fins, VDF), AeroTech L2200G, 24 Feb 2018, Bayboro NC | 5,984 StratoLoggerCF barometer (no log published) | 0.67 (barometric derivative, unscored) | `launch_weight`: FRR "the actual rocket weighed 44.3 lb", CG 66.3 in | medium: about 1 in doubt on length and fin station; "44.3 lb" is not explicitly said to include the motor; 10 mph wind |
| `ncsu-tacholycos-2024-reflight` | NC State 2024 (6.17 in x 103.9 in, 4 fins, VDF re-flight), AeroTech L1940X, 31 Mar 2024, Bayboro NC | 3,812 Eggtimer Quasar barometer (second 3,805) | not measured | `launch_weight`: FRR addendum "Field-Measured LV Weight 52.5 lb" | low: loaded CG not printed (61.5 in inferred from the stability margin), fins are design values, nose length +-1 in |

Sources and licences: Vern Knowles' site (<http://vernk.com/>: log book, per-flight data sheets, dimensioned CAD drawings, GPS tracks as KML; "All Rights Reserved": facts only, nothing copied; GPS apogees and descents are re-derived from the KML positions); Bdale Garbee's pages (<http://www.gag.com/rockets/airframes/Goblin10/>, CC BY-SA 3.0, and <http://www.gag.com/rockets/airframes/AltusARCAS/>, CC BY-SA 4.0: the ARCAS's OpenRocket file is **not** in the repository, its dimensions are transcribed with attribution, the link and the file's sha256); the teams' NASA Student Launch reports (University of Toledo, via <https://www.utrocketry.club/projects/nasa-usli-2026>; NC State, <https://ncsurocketry.org/>; no licence stated: facts only). All motors are in the bundled catalogue except the ARCAS's rebuilt reload.

**`motors/cti-n3301-arcas-2023.eng` is our estimate, not a certified curve**: the bundled catalogue's Cesaroni N3301 curve at 97.2 % of its listed impulse (18,781.5 N s), with propellant and total mass reduced by 0.303 kg, for the 303 g of propellant the flyer reports losing when he rebuilt the reload (impulse taken proportional to propellant mass). The fixture's `motor.file_note` says so and describes the unmodified alternative (drop `motor.file`: 2.8 % more impulse than the rocket had).

**`motors/amw-l1060gg.eng` and `motors/amw-m2500gg.eng`** are ThrustCurve.org's certification files of the AMW 75-3500 and 75-7600 Green Gorilla reloads (byte copies of the bundled catalogue's `data/motors/AMW/GG-75-3500.eng` and `GG-75-7600.eng`; 3,622.7 and 7,784.0 N s integrated against 3,622.62 and 7,784.4 listed), carried the way `blister` carries its K1075GG: the scorecard's lookup finds a catalogue motor by its letter-number name, and the catalogue's name for the old Animal Motor Works reloads is the propellant's letters (`GG`), so `vk-angelfire-2005-l1060gg` and `vk-angelfire-2008-m2500gg` were skipped ("no motor") in the first invocation of the 2026-12-10 run and name the files since (`motor.file_note`). `rabia` and `ezi-65-j450st` are skipped for the same reason and were left as they are.

**Conventions of this batch** (each also in the fixtures' `notes`):
* Angelfire: the two MissileWorks RRC2 deployment altimeters are **not scored as barometers** (on the ten flights of the airframe that also have a GPS apogee their mean reads -0.4 to +6.0 % above the GPS, where an ideal barometer on those 60-90 F days reads below it). Five flights are scored on the GPS apogee; the three 2005 flights, which have no published GPS figure, on the ARTS recording altimeter's barometer, and are bracket checks.
* Angelfire's accelerometer speed (ARTS) reads 4-7 % below the GPS speed where both exist and is `peak_velocity_unscored`; so are the barometric-derivative speeds of Toledo, NC State 2018 and the Goblin 10. GPS speeds are scored.
* Angelfire's five-sided fin is flown as the trapezoid of equal root chord, tip chord, area and leading-edge angle; its 7.5 degree bevels follow the hexagonal convention above; its CG is derived from the flyer's RockSim drawing.
* Three Angelfire flights leaned (11-13 degrees off vertical at burnout, or apogee 0.6-1.0 km downrange): `site.tilt_at_burnout_deg` and `measured.apogee_note` say so; the rail angle is unrecorded and left at 0. **Expected bias, written before any run:** a vertical-flight model reads a few percent high on `vk-angelfire-2006-m1419w`, `-2006-l952w` and `-2007-m1419w-a`.
* A consistency check on the Angelfire data alone (a crude constant-CD, one-dimensional integration of the catalogue curve on the logged weight, printed for peak speed and acceleration only): the measured boost is 0-25 % (acceleration) and 2-20 % (speed) below it. Not resolved; in every Angelfire fixture's `notes`.
* A nose that is not one of the harness's five shapes is flown as the shape the app's own bridge picks (`nose_shape` in `crates/bowshock-sim/src/from_model.rs`), with the true shape in `nose.source_shape` / `nose.power`: Toledo and, corrected in this batch, Wildhorn (both power series 0.5, flown `von-karman`).
* New optional keys, ignored by the harnesses: `split`, `confidence_reason`, `site.*_source`, `site.tilt_at_burnout_deg`, `measured.apogee_note`, `measured.apogee_uncertainty_pct`, `nose.source_shape`, `nose.power`, `motor.file_note`, `measured.descent_unlogged`.

### Split of the fifth batch (decided before any of these flights was flown, and without looking at any prediction)

All 14 are **holdout** (no id is added to `flights.toml`; every unlisted fixture is holdout). None was used to decide a model change. The eight Angelfire flights are one airframe and stay on one side. The flights were chosen on provenance alone (a weight recorded for the flight, an identified motor, dimensioned geometry, nothing active changing the drag); what was seen of them before the split was fixed is the sources' own predictions (quoted in `notes`), the crude boost check above, and a third party's index of Student Launch reports, none of which is a Bowshock result.

### Rejected in this round, with the reason

* **RocketPy's example flights** (<https://github.com/RocketPy-Team/RocketPy>, MIT): NDRT 2020 (the notebook's mass is the CDR's design weight, the vehicle carried drag tabs, the FRR was not reachable), Bella Lui (no weighing stated, no fin thickness, Mach about 0.3), Valetudo and Juno III (student-built motors), Halcyon, Defiance and Hedy (hybrid or liquid), Camoes (air brakes), Astra, Genesis, Cavour, Andromeda, Erebus-11, Lince and Valkyrie (masses to four decimals with no weighing stated, no fin thickness or section).
* **Vern Knowles' other flights**: three Angelfire M1939W flights of 2006-2007 with GPS apogees (weight "Approx 52 lbs", which the 2007 weighings contradict by about 4 lb), Angelfire's seven flights with no weight; Wildfire's seven later weighed flights (an external mirror hood clamped to the airframe, not recorded per flight); Scorpion (two forward sections, the configuration per flight is unknown); Vulcan (a freeform fin with no dimensions); Starfire (air-start cluster, motor not in the catalogue).
* **Bdale Garbee's "Corporate Colors"** (Loki M3464, Mach 3.1, 32,635 ft, design file CC BY-SA 4.0): no weight recorded for the flight; a `design_file` candidate. "Meh-ga Nuke": research motors.
* **Student Launch** (about 25 flights): motor anomalies, air brakes, weathercocking, a "weight" that is a table sum, altimeters that disagree. Closest miss: University of Florida 2024 (39.08 lb and CG recorded at the launch site, L1150R, 4,606 ft), whose reachable report copies are cut off before the fin and nose geometry.
* **IREC 2025 (all 149 reports), EuRoC, Launch Canada**: the reports are written before check-in, so their weights are not flown weights; none states a weighed flown mass with full geometry and no active control. **Papers and theses** (about 30): no printed mass or fin dimensions, or model rockets far below Mach 0.3; closest miss the LMU "Ascanius" thesis (I216, 3,556 ft, 3.077 kg not stated as weighed).
