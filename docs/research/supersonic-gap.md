# The supersonic gap: Bowshock against RASAero II and against measured flight data, Mach 1.2 to 4

Made 2026-12-10 on `45b9b0d` (42 flights); integrated the same day on `6ce909e`, after 14 holdout flights had been added by others (56 flights; section 5.1 has the numbers there and the clean test of the atmosphere on those 14). The numbers of sections 1 to 5 are those of `45b9b0d` unless they say otherwise. The changes it supports are `docs/aero-changelog.md` entries 23 (the atmosphere) and 24 (the Qu8k fixture, two coast-drag datasets).
**Afterwards (entry 27, `swept-fins.md`): the swept-fin wave-drag item was decided by new data and a relief was added to the model; every flight and drag number below is the state before that change** (FMJ BALLS 005 / Black Rock 6 / Kline-Rogers / Kinsel / Don't Debate This / Qu8k read -2.9 / +1.7 / -8.3 / +8.0 / +7.5 / -7.2 % now; the eight flights above Mach 1.2: Bowshock 8.3 %, RASAero II 5.8 %, and 6.6 % against 6.7 % without Proteus 6 and Qu8k).
`--sealed` was never run, `tmx2774-aft-fin-planforms` was neither scored nor viewed, and no aerodynamic term was fitted. `[INFERENCE]` marks a conclusion that is not a
direct reading. Holdout data were looked at; section 8 says exactly which.

## 1. Answer

1. **The two worst flights were not what they seemed.** Qu8k (+30.0 %) and Proteus 6 (+25.5 %) carried the whole "Mach above 2.5" holdout band. Three things made those numbers, and two of them are not aerodynamics:
   * **The atmosphere was not hydrostatic** (fixed, entry 23). The model took the ISA pressure at every height and only warmed the air, so on an 80 F desert day its density was 5 % low at 5 km above the pad and 12-17 % low from 11 to 20 km (1 534 radiosondes, section 4.1). Worth 5 to 7 points of apogee on the flights that climb above 12 km; tenths of a point on the low ones.
   * **Qu8k flew a motor that did not exist.** RASAero II's `Q18000` entry is a BurnSim export of 144.3 kN s; the flight's own accelerometer record, published by the builder, shows 129.7 kN s as flown and a peak of 3 200 ft/s where the entry flies 3 893 ft/s. The rocket was tower-launched and had no rail guide; RASAero II's example file gives it one. Its measured coast drag at Mach 2.0-2.8 agrees with Bowshock's (mean +0.6 %, -11 to +13 %); RASAero II's file is 36-45 % above the measurement at Mach 2.4-2.8, and RASAero II's published -4.3 % on this flight is that extra drag cancelling the extra impulse (section 4.2). The fixture now flies the thrust the record gives and no guide: **-9.6 %** against the published apogee, -2.1 % against the apogee the same record gives once its 0.08 g offset is removed `[INFERENCE]`.
   * **Proteus 6 has a real coast-drag deficit in Bowshock.** The published velocity traces of its two accelerometers decelerate 1.25 to 1.35 times faster than Bowshock's drag at every Mach number from 2.8 to 1.4; RASAero II's table is 0 to 11 % above them (section 4.3). From the traces' state after burnout Bowshock's coast ends 13 % high; the other 6 points of its +19.4 % are the boost of a six-point motor entry that burns 0.9 s later than the flight did.
2. **Term by term, RASAero II differs from Bowshock in five places** (section 3): rail guides (2.6-3.4 times Bowshock's), a friction-like fin term (1.5-2.0 times), fin wave drag (near zero until the leading edge is supersonic, equal above), base drag (20-35 % lower at Mach 1.2-1.5, 30-50 % higher from Mach 2.5) and roughness (no fade with Mach). Bare bodies agree within -5 to +11 %.
3. **Which side the measurements take:**
   * *rail guides*: Proteus 6's coast wants RASAero II's value, if the excess is the guides; Qu8k has none and cannot say; the 13 subsonic flights with a recorded launch weight do not want it; no published protuberance drag is near it. **Undecided, not changed.** *Decided after this note (changelog 28): measured cylinders standing on a wall under a turbulent boundary layer (RAE TM Aero 1538, Mach 0.2-2.8) are 0.8-1.1 on the frontal area when as tall as the layer and 1.2-1.5 in the free stream; RASAero II's 2.8 is twice the infinite cylinder. Bowshock's level stands, and Proteus 6's excess is not its guides.*
   * *clean rocket at Mach 2-2.8* (everything but guides): Qu8k's measured coast sides with Bowshock; RASAero II without its guides is 2-16 % above the measurement. **Bowshock.**
   * *fin wave drag below the leading edge's sonic Mach number*: the three optical-track flights with swept plate fins (FMJ twice, Kline-Rogers: -6.3, -0.8, -12.6 % after entry 23) are consistent with less of it; the registry's swept research fins rejected a sweep relief before (entry 12). **Decided by data after this note: entry 27 and `swept-fins.md`** (NACA Report 1238: wave drag behind a subsonic leading edge is a measured fraction of the plateau, 0.13 at `tan(eps)/tan(mu)` = 0.22 to 0.66 at the sonic leading edge; relief adopted for fins with an unswept trailing edge; the FMJ and Kline-Rogers apogees move to -2.9 / +1.7 / -8.3 %).
   * *friction-like fin term, base level above Mach 2.5, roughness at Mach 3*: the totals that contain them (Qu8k, the FMJ and Don't Debate This apogees) do not ask for RASAero II's higher values. **None changed.**
4. **After the changes** (section 5): holdout flights 10.13 % / +7.73 % -> **8.93 % / +5.08 %** (9.53 / +6.56 with the atmosphere alone); training 6.54 / +4.45 -> 6.20 / +4.21; flights peaking at Mach 1.2 or more, holdout 13.1 / +8.7 -> 8.4 / -1.3; below Mach 1.2 the holdout moves by +0.10 and the training by -0.57. The registry is untouched but for two new training folders.
   On `6ce909e` (36 holdout flights): 12.21 % / +10.60 % -> **11.39 % / +8.90 %**. The 14 flights added there, which the atmosphere change had never seen: 15.48 / +15.11 -> 15.26 / +14.88 (section 5.1).
5. **Is RASAero II still better supersonic?** On the eight RASAero II flights that pass Mach 1.2 (training and holdout): RASAero II's published apogees 5.8 % mean error, Bowshock 8.3 % now (11.8 % before); on the six without Proteus 6 and Qu8k, 6.7 % against 6.2 % (6.5 % before). RASAero II's figure for Qu8k is a fitted one (above), and its apogees are geometric where four of the measurements are not `[the note in section 4.6]`. On the two flights with a flight record, Bowshock's coast is right on the clean one and 13 % high on the one with guides; RASAero II's is 11 % low on the clean one and 3 % low on the other.

## 2. What was run

* **RASAero II 1.0.2.0** in the Windows VM (`tools/compare-rasaero/vm/`): the Aero Plots table (Mach 0.01-25, sea level, Cd power-off and power-on) of the eight example files whose flights pass Mach 1.2 (Proteus 6, Qu8k, Kinsel A-601, FMJ BALLS 005, FMJ Black Rock 6, Kline-Rogers L500, Don't Debate This, Torrent) and of 131 variants that change one thing each: all turbulent; no rail guides; fins 0.1 mm thick; no fins; no fins and a nozzle exit as wide as the base; no boat-tail; sharp nose; fin leading-edge radius 0 / 0.02 in; square, rounded, double-wedge and biconvex fins; bevels twice as long; zero roughness and Rough Camouflage Paint; a thin fin can (`tools/flight-comparison/rasaero_aero.py supersonic`). 139 tables, trimmed to `tools/supersonic-gap/rasaero-aero-supersonic.csv`. Eight flights at other site temperatures (section 4.6). The example files were read from a local install and are not in the repository.
* **Bowshock**: `examples/supersonic_gap.rs` (`sea`: Cd by term at RASAero II's condition and surface setting; `grid`: on Mach and Reynolds number, for flight conditions; `fly`: one flight, optionally on a drag table with another program's terms).
* **Flight records** (new): Qu8k's R-DAS accelerometer file (200 Hz, the builder's site) and the Reno radiosondes of its day; the two accelerometer velocity traces of Proteus 6 (digitised from RASAero II's flight-comparison page). Reductions: `tools/supersonic-gap/qu8k_reduce.py`, `proteus6_reduce.py`.
* **Radiosondes**: 3 072 soundings of eight US stations from NOAA's IGRA v2 (`atmosphere_soundings.py`).
* Both programs refer every coefficient to the largest body section (the fin can where there is one; checked on the thin-can variants). RASAero II's terms are differences of its own tables; its code was not read.

## 3. Cd by term, RASAero II against Bowshock

Sea level, alpha 0, RASAero II's surface setting on both sides, all turbulent. `fins 0.1 mm thick` is the increment of paper-thin fins over the bare body (friction and whatever interference the program has); `fin thickness` is the rest of the fin drag (wave drag, edges). RASAero II's base is the power-off less the power-on Cd of the bare body with a full-width nozzle; above Mach 2 that split is doubtful (its base term jumps 9 % at Mach 2.5 on every rocket) and only the `bare body` row is safe there. Bowshock's Qu8k has no guides (the rocket had none); RASAero II's file has.

Mach 1.5: RASAero II / Bowshock

| term | proteus-6 | qu8k | kinsel-a601 | fmj-balls-005 | fmj-black-rock-6 | kline-rogers-l500 | dont-debate-this | torrent |
|---|---|---|---|---|---|---|---|---|
| total, all turbulent | 0.763 / 0.545 | 0.586 / 0.488 | 0.930 / 0.867 | 0.608 / 0.682 | 0.853 / 0.936 | 0.640 / 0.752 | 0.502 / 0.488 | 0.853 / 0.573 |
| bare body | 0.431 / 0.388 | 0.374 / 0.352 | 0.429 / 0.444 | 0.523 / 0.516 | 0.767 / 0.770 | 0.444 / 0.441 | 0.419 / 0.440 | 0.611 / 0.413 |
| base | 0.103 / 0.109 | 0.095 / 0.096 | 0.148 / 0.188 | 0.148 / 0.188 | 0.148 / 0.188 | 0.148 / 0.188 | 0.148 / 0.188 | 0.148 / 0.188 |
| fins 0.1 mm thick | 0.056 / 0.035 | 0.089 / 0.048 | 0.105 / 0.067 | 0.078 / 0.040 | 0.078 / 0.040 | 0.182 / 0.112 | 0.083 / 0.047 | 0.004 / 0.039 |
| fin thickness | 0.045 / 0.041 | 0.006 / 0.088 | 0.290 / 0.319 | 0.007 / 0.126 | 0.007 / 0.126 | 0.013 / 0.199 | 0.000 / 0.000 | 0.151 / 0.088 |
| guides | 0.231 / 0.081 | 0.118 / 0.000 | 0.106 / 0.037 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.087 / 0.033 |
| power-on credit | 0.095 / 0.102 | 0.076 / 0.067 | 0.033 / -0.030 | 0.051 / 0.144 | 0.051 / 0.144 | 0.029 / -0.039 | 0.053 / 0.064 | 0.023 / -0.047 |
| RASAero II only: bare body: rough - smooth | +0.066 | +0.043 | +0.058 | +0.076 | +0.074 | +0.084 | +0.059 | +0.066 |
| RASAero II only: rough (30 um) - file surface | +0.095 | +0.064 | +0.082 | +0.115 | +0.113 | +0.179 | +0.077 | +0.066 |
| RASAero II only: fin LE radius (file) | – | +0.002 | +0.005 | – | – | – | +0.001 | – |
| RASAero II only: LE radius 0.02 in added | +0.019 | – | – | +0.003 | +0.002 | +0.010 | – | +0.000 |
| RASAero II only: boat-tail | +0.006 | +0.006 | – | – | – | – | – | – |
| RASAero II only: transition (file - all turbulent) | -0.006 | +0.000 | +0.000 | -0.007 | -0.007 | -0.022 | +0.000 | -0.001 |
| Bowshock only: headline (20 um) total | 0.591 | 0.488 | 0.867 | 0.738 | 0.991 | 0.848 | 0.488 | 0.627 |

Mach 2.0: RASAero II / Bowshock

| term | proteus-6 | qu8k | kinsel-a601 | fmj-balls-005 | fmj-black-rock-6 | kline-rogers-l500 | dont-debate-this | torrent |
|---|---|---|---|---|---|---|---|---|
| total, all turbulent | 0.632 / 0.443 | 0.523 / 0.373 | 1.026 / 0.744 | 0.563 / 0.568 | 0.793 / 0.777 | 0.606 / 0.589 | 0.416 / 0.424 | 0.752 / 0.490 |
| bare body | 0.348 / 0.321 | 0.302 / 0.281 | 0.356 / 0.360 | 0.440 / 0.432 | 0.670 / 0.640 | 0.366 / 0.369 | 0.342 / 0.354 | 0.528 / 0.340 |
| base | 0.103 / 0.084 | 0.095 / 0.074 | 0.149 / 0.145 | 0.149 / 0.145 | 0.149 / 0.145 | 0.149 / 0.145 | 0.149 / 0.145 | 0.149 / 0.145 |
| fins 0.1 mm thick | 0.046 / 0.030 | 0.073 / 0.039 | 0.088 / 0.054 | 0.064 / 0.034 | 0.064 / 0.034 | 0.148 / 0.096 | 0.068 / 0.039 | 0.004 / 0.033 |
| fin thickness | 0.029 / 0.027 | 0.041 / 0.053 | 0.487 / 0.299 | 0.059 / 0.102 | 0.059 / 0.102 | 0.092 / 0.124 | 0.005 / 0.032 | 0.140 / 0.090 |
| guides | 0.209 / 0.066 | 0.106 / 0.000 | 0.095 / 0.031 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.079 / 0.027 |
| power-on credit | 0.095 / 0.076 | 0.076 / 0.055 | 0.034 / -0.015 | 0.052 / 0.067 | 0.052 / 0.067 | 0.029 / -0.020 | 0.054 / 0.026 | 0.023 / -0.027 |
| RASAero II only: bare body: rough - smooth | +0.053 | +0.034 | +0.046 | +0.060 | +0.058 | +0.067 | +0.047 | +0.052 |
| RASAero II only: rough (30 um) - file surface | +0.075 | +0.051 | +0.065 | +0.091 | +0.089 | +0.141 | +0.061 | +0.052 |
| RASAero II only: fin LE radius (file) | – | +0.003 | +0.007 | – | – | – | +0.002 | – |
| RASAero II only: LE radius 0.02 in added | +0.024 | – | – | +0.004 | +0.004 | +0.017 | – | +0.000 |
| RASAero II only: boat-tail | +0.002 | +0.002 | – | – | – | – | – | – |
| RASAero II only: transition (file - all turbulent) | -0.004 | +0.000 | +0.000 | -0.005 | -0.005 | -0.014 | +0.000 | -0.001 |
| Bowshock only: headline (20 um) total | 0.471 | 0.373 | 0.744 | 0.602 | 0.811 | 0.654 | 0.424 | 0.524 |

Mach 3.0: RASAero II / Bowshock

| term | proteus-6 | qu8k | kinsel-a601 | fmj-balls-005 | fmj-black-rock-6 | kline-rogers-l500 | dont-debate-this | torrent |
|---|---|---|---|---|---|---|---|---|
| total, all turbulent | 0.512 / 0.334 | 0.410 / 0.253 | 0.719 / 0.602 | 0.447 / 0.413 | 0.652 / 0.594 | 0.477 / 0.416 | 0.316 / 0.283 | 0.639 / 0.382 |
| bare body | 0.252 / 0.233 | 0.214 / 0.194 | 0.258 / 0.251 | 0.338 / 0.324 | 0.544 / 0.504 | 0.268 / 0.267 | 0.244 / 0.238 | 0.428 / 0.241 |
| base | 0.086 / 0.052 | 0.079 / 0.046 | 0.124 / 0.090 | 0.124 / 0.090 | 0.124 / 0.090 | 0.124 / 0.090 | 0.124 / 0.090 | 0.124 / 0.090 |
| fins 0.1 mm thick | 0.034 / 0.022 | 0.054 / 0.026 | 0.067 / 0.036 | 0.047 / 0.026 | 0.047 / 0.026 | 0.109 / 0.072 | 0.050 / 0.025 | 0.004 / 0.025 |
| fin thickness | 0.018 / 0.016 | 0.036 / 0.033 | 0.298 / 0.286 | 0.062 / 0.063 | 0.062 / 0.063 | 0.100 / 0.077 | 0.022 / 0.020 | 0.128 / 0.091 |
| guides | 0.209 / 0.062 | 0.106 / 0.000 | 0.095 / 0.029 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.000 / 0.000 | 0.079 / 0.025 |
| power-on credit | 0.079 / 0.048 | 0.064 / 0.036 | 0.028 / 0.013 | 0.043 / 0.029 | 0.043 / 0.029 | 0.024 / 0.010 | 0.044 / 0.030 | 0.019 / 0.007 |
| RASAero II only: bare body: rough - smooth | +0.032 | +0.020 | +0.028 | +0.036 | +0.035 | +0.040 | +0.028 | +0.032 |
| RASAero II only: rough (30 um) - file surface | +0.045 | +0.034 | +0.044 | +0.055 | +0.053 | +0.084 | +0.041 | +0.031 |
| RASAero II only: fin LE radius (file) | – | +0.005 | +0.010 | – | – | – | +0.004 | – |
| RASAero II only: LE radius 0.02 in added | +0.028 | – | – | +0.007 | +0.007 | +0.028 | – | +0.000 |
| RASAero II only: boat-tail | +0.002 | +0.002 | – | – | – | – | – | – |
| RASAero II only: transition (file - all turbulent) | -0.002 | +0.000 | +0.000 | -0.002 | -0.002 | -0.007 | +0.000 | -0.000 |
| Bowshock only: headline (20 um) total | 0.337 | 0.253 | 0.602 | 0.417 | 0.597 | 0.432 | 0.283 | 0.386 |

Full tables at Mach 1.2 to 4, with the section and roughness variants: `tools/supersonic-gap/run.sh`.

What RASAero II's terms look like from its outputs:

* **Rail guides**: a constant coefficient of 2.8 on the frontal area `2 d h` of two guides from Mach 2 up, 3.1 at Mach 1.5, 3.8 at Mach 1.2 (Proteus 6: 0.209 / 0.231 / 0.283 of Cd; Kinsel 0.095 / 0.106 / 0.129; Qu8k's file 0.106 / 0.118 / 0.144). Bowshock: a cylinder in the boundary layer, 0.8-0.9 on the same area (0.061-0.066 on Proteus 6 from Mach 2; 0.089 at Mach 1.2).
* **Thin fins** (sharp sections): 1.5-2.0 times Bowshock's fin friction from Mach 1.2 to 3 (2.5 at Mach 4); nothing for Torrent's `Rounded` fins, whose whole drag is in the thickness term, with or without roughness (the same finding as below Mach 1, `docs/research/ork-gap.md`).
* **Fin wave drag**: none below the Mach number at which the leading edge turns sonic (Don't Debate This, 69 degrees of sweep: 0.000 at Mach 1.5, 0.005 at 2, 0.022 at 3; FMJ, 63 degrees: 0.007, 0.059, 0.062; Kline-Rogers, 63 degrees), then Bowshock's value within 5 % (0.062 / 0.063 and 0.022 / 0.020 at Mach 3). Bowshock charges the two-dimensional wedge value from the transonic ramp up whatever the sweep: 0.126 on the FMJ fins at Mach 1.5. On Kinsel's 45-degree bevels RASAero II exceeds it at Mach 2 (0.487 against 0.299).
* **Base**, cylindrical, on the base area: 0.148 from Mach 1.2 to 2.0, 0.162 at 2.5, 0.124 at 3, 0.104 at 3.5, 0.086 at 4, the same for every rocket; times the area ratio for a boat-tail. Bowshock (the Aeroprediction mean curve): 0.225, 0.188, 0.145, 0.111, 0.090, 0.070, 0.065.
* **Roughness** (Rough Camouflage Paint against zero): +0.04 to +0.06 of the bare body's Cd at Mach 2 and still +0.02 to +0.04 at Mach 3-4 (10-14 %). Bowshock's roughness effect is gone above Mach 2 at these Reynolds numbers (its 20 um headline and RASAero II's zero setting give the same Cd there).
* **Power-on**: the base times the exit-area ratio at every Mach number. Bowshock's jet model takes more off below Mach 1.5 and less above Mach 2.
* **Leading-edge radius, nose bluntness, boat-tail, transition**: 0.001-0.03 each.
* **Torrent's fin can** (a 4.125 in sleeve on the 4 in tube, 0.05 in shoulder): RASAero II charges it 0.18-0.22 of Cd from Mach 1.2 up and 0.006 at Mach 0.8, which is 3.6 on the step's annulus, more than a stagnation pressure. Bowshock's fixture has no can at all (the flights README, "where fixtures differ"), so its Torrent bare body is 0.19 below RASAero II's; a forward-facing step at stagnation pressure would be about 0.1 `[INFERENCE]`. Torrent (training, +11.1 %) is high partly for that; the fixture was not changed here.

### The apogee RASAero II's terms carry

Bowshock flown on a sea-level drag table, RASAero II's groups put in one after the other (cumulative; `terms.py walk`); percent of the last column's apogee. The flights are Bowshock's (its atmosphere, thrust with altitude and jet model), so the last table column is RASAero II's whole power-off table in Bowshock's flight, not RASAero II's flight.

| fixture | Bowshock on its own table: apogee ft | + RASAero II's guides | + its fins | + its bare body (all of its power-off table) | RASAero II's own flight (its file): apogee ft, peak ft/s, s | guides % | fins % | body % |
|---|---|---|---|---|---|---|---|---|
| proteus-6 | 102620 | 77595 | 75511 | 72509 (3010 ft/s, 63.6 s) | 81499, 3063, 68.7 | +34.5 | +2.9 | +4.1 |
| qu8k | 109783 | 84109 | 79977 | 77106 (2959 ft/s, 68.0 s) | 119684, 3753, 85.9 | +33.3 | +5.4 | +3.7 |
| kinsel-a601 | 43543 | 40638 | 37613 | 38215 (2024 ft/s, 47.1 s) | 41098, 2089, 49.1 | +7.6 | +7.9 | -1.6 |
| fmj-balls-005 | 36804 | 36804 | 37197 | 37030 (2587 ft/s, 43.4 s) | 38772, 2567, 45.1 | +0.0 | -1.1 | +0.5 |
| fmj-black-rock-6 | 30689 | 30689 | 30640 | 31079 (2765 ft/s, 38.9 s) | 32548, 2744, 40.4 | +0.0 | +0.2 | -1.4 |
| kline-rogers-l500 | 23800 | 23800 | 23650 | 23563 (2144 ft/s, 31.2 s) | 26509, 2229, 34.1 | +0.0 | +0.6 | +0.4 |
| dont-debate-this | 59934 | 59934 | 56329 | 57192 (3421 ft/s, 52.9 s) | 61982, 3469, 55.5 | +0.0 | +6.3 | -1.5 |
| torrent | 15725 | 14635 | 14240 | 13744 (1399 ft/s, 27.1 s) | 13717, 1404, 27.1 | +7.9 | +2.9 | +3.6 |

Qu8k's row is not comparable (Bowshock flies the thrust of the record, RASAero II its motor entry). On the other six that climb above 9 km Bowshock on RASAero II's whole table lands 4 to 11 % below RASAero II's own flight of the same file, and level with it on Torrent (14 000 ft). Section 4.6 has why: RASAero II's air aloft is thinner than the hydrostatic column `[INFERENCE from its sensitivity to the site temperature]`.

## 4. Each difference against measured data

### 4.1 The atmosphere (entry 23; not an aerodynamic term)

`atmosphere.rs` gave the ISA pressure of the geometric height and the ISA temperature plus the site's offset at every height. Over a site warmer than the ISA that column has too little air in it everywhere above the ground. Model density less the radiosonde's, mean / rms %, with each station's own height and surface temperature as the site (00 UTC, afternoon in the western US; `atmosphere_soundings.py score`):

| ground against ISA (soundings) | model | 1 km | 3 km | 5 km | 8 km | 11 km | 15 km | 20 km | 30 km |
|---|---|---|---|---|---|---|---|---|---|
| 10 K or more above (715) | before | -1.9 / 2.2 | -4.0 / 4.4 | -5.3 / 5.8 | -8.2 / 8.6 | -12.4 / 13.0 | -16.5 / 17.2 | -11.5 / 12.1 | -6.8 / 8.1 |
| | hydrostatic, offset at every height | -1.2 / 1.6 | -1.6 / 2.2 | -1.3 / 1.9 | -1.3 / 1.7 | -2.5 / 3.1 | -2.4 / 4.5 | +10.1 / 11.1 | +30.4 / 31.9 |
| | **hydrostatic, offset fading to 11 km (now)** | -0.6 / 1.2 | -0.0 / 1.1 | +1.2 / 1.5 | +1.9 / 2.2 | -0.6 / 2.0 | -5.3 / 6.4 | +0.4 / 2.3 | +5.3 / 6.3 |
| | fading to 8 km | -0.3 / 1.0 | +0.7 / 1.2 | +2.3 / 2.5 | +2.2 / 2.6 | -2.1 / 2.9 | -6.7 / 7.6 | -1.1 / 2.4 | +3.7 / 5.0 |
| | fading to 15 km | -0.8 / 1.3 | -0.5 / 1.3 | +0.5 / 1.1 | +0.9 / 1.4 | -0.6 / 1.9 | -3.1 / 4.8 | +2.7 / 3.8 | +7.8 / 8.6 |
| within 10 K (703) | before | -0.4 / 1.4 | +0.2 / 1.8 | -0.0 / 2.1 | -1.4 / 3.2 | -2.2 / 5.6 | -4.8 / 7.5 | -2.3 / 4.7 | +3.1 / 5.5 |
| | **now** | -0.2 / 1.3 | +0.7 / 1.6 | +0.8 / 1.6 | -0.1 / 1.6 | -0.6 / 3.2 | -3.2 / 4.9 | -0.7 / 2.3 | +5.0 / 6.3 |
| 10 K or more below (116) | before | +1.5 / 2.7 | +5.5 / 6.1 | +7.4 / 8.0 | +9.2 / 9.9 | +14.9 / 16.3 | +13.5 / 14.7 | +12.7 / 13.7 | +16.0 / 17.5 |
| | hydrostatic, offset at every height | +0.7 / 2.3 | +2.8 / 3.4 | +2.6 / 3.0 | +0.8 / 2.0 | +1.8 / 4.8 | -5.0 / 6.1 | -12.1 / 12.9 | -18.4 / 19.5 |
| | **now** | +0.1 / 2.1 | +1.1 / 2.1 | +0.2 / 1.4 | -2.0 / 2.7 | +0.1 / 4.4 | -1.1 / 3.2 | -1.8 / 2.7 | +2.5 / 4.8 |
| desert stations, July (143) | before | -2.7 / 2.8 | -6.1 / 6.2 | -8.1 / 8.2 | -11.3 / 11.4 | -17.0 / 17.2 | -22.3 / 22.5 | -16.2 / 16.2 | -12.2 / 12.4 |
| | **now** | -0.8 / 1.0 | -0.5 / 0.7 | +1.2 / 1.4 | +3.1 / 3.2 | -0.6 / 1.9 | -6.9 / 7.2 | +0.4 / 1.1 | +4.6 / 5.0 |
| Bismarck and Buffalo, January (98) | before | +1.9 / 2.9 | +5.6 / 6.2 | +7.6 / 8.2 | +9.2 / 10.1 | +14.9 / 16.6 | +13.9 / 15.1 | +13.1 / 14.2 | +17.0 / 18.7 |
| | **now** | +0.4 / 2.1 | +1.2 / 2.0 | +0.2 / 1.4 | -2.1 / 2.8 | -0.2 / 4.3 | -1.0 / 2.7 | -1.7 / 2.6 | +2.8 / 5.2 |

* Hydrostatic with the offset at every height is right to 15 km and then 10-40 % too dense: the stratosphere does not follow the ground. A linear fade to the ISA tropopause is within 2.3 % rms to 11 km and at 20 km on warm days; what is left is the tropopause itself (-5 % at 15 km on warm days, where the real tropopause is higher and colder than the ISA's) and +4 to +5 % at 25-30 km.
* Fade tops of 8 and 15 km and holding the offset for the first 1.5 km are within 1-2 points of it below 11 km (the 15 km top is better at 5-15 km and worse above; the 8 km top the reverse). The 11 km top is an own choice.
* Given the sounding's own surface pressure instead of the ISA's the rms at 0.5-1 km falls from 1.0-1.2 to 0.7-0.9 %: a site-pressure input would buy that much. `Launch` has none; the wind profile is untouched (heights above the pad).
* 1 538 early-morning soundings (12 UTC): every hydrostatic option reads 1-2 % too dense in the first 5 km, because a morning ground temperature sits under an inversion.
* Qu8k's day (Reno, 30 Sep 2011, 12 UTC and 1 Oct 00 UTC): from the record's state after burnout the coast ends at 112 456 ft with the radiosondes, 112 625 ft with the new model at the fixture's site and 115 498 ft with the old one.

### 4.2 Qu8k: the motor, the guide and the coast drag (entry 24)

Source: Derek Deville's flight report and R-DAS file, <https://www.ddeville.com/copy-of-black-dragon>. `qu8k_reduce.py` prints everything below.

* **The record has an offset of +0.08 g.** It reads +0.06 to +0.08 g from 50 to 85 s, above 29 km, where the drag is under 0.02 g, and 1.1 g on the pad. With Bowshock's drag of that part added the offset is +0.065 to +0.09 g in five windows. Without removing it the coast Cd passes through zero at Mach 1.5. `[INFERENCE: an instrument offset, constant over the flight; a tracking-smoke grain was burning in the forward closure and its thrust cannot be told from an offset with these data.]`
* **The apogee.** Integrated as recorded: 122 200 ft at 91.4 s (the report: 121 478 ft, and "an approximation of 92 seconds" from the video). With 0.08 g removed: 112 100 ft at 85.0 s. The published apogee is probably 8 % high; the fixture keeps the published number and carries the other as `apogee_offset_removed_ft`.
* **The thrust.** `F = m a + D` with the mass by the impulse delivered and Bowshock's own power-on drag (13 % of the impulse): 129.7 kN s as flown over 11.1 s, 12-13.7 kN for 9 s (delivered specific impulse 191 s on the report's 153 lb of propellant); 122.8 kN s sea-level equivalent. RASAero II's `Q18000`: 144.3 kN s at sea level in 10.0 s, 14-19.6 kN, "Exported from BurnSim" by its own comment. Bowshock flew that entry to 3 893 ft/s and RASAero II to 3 753; the record peaks at 3 178 ft/s (3 206 as recorded; the report: 2 185 mph).
* **No rail guide.** The report: launch lugs and rail guides "create lots of drag. By removing these parts, simulations showed I was able to increase peak altitude by over 10,000 feet", hence his own tower. RASAero II's example file has a guide of 1.021 x 1.021 in on the fin can, 0.106 of its Cd from Mach 2 up.
* **Coast Cd** (burnout mass 73.25 kg, the 8.375 in can's area, the day's radiosondes; Bowshock at the flight's Reynolds number, RASAero II's table at sea level):

| s | Mach | Re/m | measured, 0.08 g removed (0.06 .. 0.10) | as recorded | Bowshock, no guides | Bowshock, the file's guides | RASAero II, its file | RASAero II, no guides | measured / Bowshock no guides |
|---|---|---|---|---|---|---|---|---|---|
| 14.0 | 2.79 | 2.47e+07 | 0.318 (0.314 .. 0.322) | 0.303 | 0.282 | 0.315 | 0.432 | 0.325 | 1.13 |
| 15.0 | 2.72 | 2.22e+07 | 0.314 (0.309 .. 0.318) | 0.296 | 0.289 | 0.322 | 0.439 | 0.332 | 1.09 |
| 16.0 | 2.66 | 1.98e+07 | 0.322 (0.317 .. 0.327) | 0.302 | 0.296 | 0.330 | 0.446 | 0.340 | 1.09 |
| 17.0 | 2.59 | 1.74e+07 | 0.323 (0.317 .. 0.328) | 0.300 | 0.304 | 0.338 | 0.454 | 0.347 | 1.06 |
| 18.0 | 2.52 | 1.52e+07 | 0.333 (0.326 .. 0.340) | 0.307 | 0.313 | 0.347 | 0.463 | 0.356 | 1.06 |
| 19.0 | 2.46 | 1.33e+07 | 0.326 (0.318 .. 0.333) | 0.295 | 0.322 | 0.356 | 0.471 | 0.364 | 1.01 |
| 20.0 | 2.40 | 1.18e+07 | 0.333 (0.324 .. 0.342) | 0.299 | 0.330 | 0.363 | 0.478 | 0.371 | 1.01 |
| 21.0 | 2.33 | 1.00e+07 | 0.340 (0.329 .. 0.350) | 0.299 | 0.342 | 0.375 | 0.488 | 0.381 | 0.99 |
| 22.0 | 2.28 | 8.91e+06 | 0.337 (0.326 .. 0.349) | 0.291 | 0.350 | 0.384 | 0.495 | 0.388 | 0.96 |
| 23.0 | 2.23 | 7.90e+06 | 0.324 (0.311 .. 0.338) | 0.272 | 0.359 | 0.393 | 0.502 | 0.395 | 0.90 |
| 24.0 | 2.18 | 6.96e+06 | 0.333 (0.318 .. 0.348) | 0.273 | 0.369 | 0.402 | 0.509 | 0.403 | 0.90 |
| 25.0 | 2.13 | 6.06e+06 | 0.355 (0.338 .. 0.373) | 0.287 | 0.380 | 0.414 | 0.517 | 0.411 | 0.93 |
| 26.0 | 2.07 | 5.29e+06 | 0.367 (0.347 .. 0.388) | 0.287 | 0.392 | 0.425 | 0.521 | 0.415 | 0.94 |
| 27.0 | 2.02 | 4.69e+06 | 0.358 (0.335 .. 0.382) | 0.267 | 0.402 | 0.435 | 0.523 | 0.416 | 0.89 |
| 28.0 | 1.97 | 4.14e+06 | 0.375 (0.349 .. 0.402) | 0.272 | 0.413 | 0.446 | 0.525 | 0.418 | 0.91 |
| 30.0 | 1.89 | 3.30e+06 | 0.337 (0.303 .. 0.372) | 0.203 | 0.433 | 0.466 | 0.530 | 0.424 | 0.78 |
| 33.0 | 1.74 | 2.21e+06 | 0.315 (0.262 .. 0.368) | 0.109 | 0.472 | 0.508 | 0.545 | 0.437 | 0.67 |

  Measured over Bowshock without guides: 1.13 at Mach 2.8, 1.01 at Mach 2.4, 0.89-0.94 at Mach 2.0-2.2. The measured Cd is level (0.32-0.36) where the model rises 0.28 -> 0.40 as the rocket slows and climbs. `[INFERENCE]` More friction than the adiabatic-wall law right after burnout, when the aluminium skin is far colder than the recovery temperature, would do the first half of that (section 6); it is not modelled and was not fitted.
* **Coast from the record's state at 13.5 s**: Bowshock without guides +0.3 % (offset removed) or -5.6 % (as recorded) against the record's own apogee; with the file's guide -2.9 / -8.6 %; RASAero II's file -11.5 / -16.8 %.
* **The fixture now**: no guide, the thrust of the record (`motors/qu8k-flight-accelerometer.eng`, sea-level equivalent, 0.08 g removed): 109 800 ft, peak 3 183 ft/s. -9.6 % against the published 121 478 ft; -2.1 % against 112 100 ft. With the file's guide it would be 100 100 ft.

### 4.3 Proteus 6: the boost and the coast drag

Source: the velocity plot of <https://www.rasaero.com/comp-flight-Proteus6.htm> (one trace per ARTS accelerometer, 0-50 s), digitised (`proteus6_reduce.py`; the digitised peaks are 3 238 and 3 157 ft/s, mean 3 198, the page says 3 201).

* **The boost and the thrust-curve start (the open issue).** The traces peak at 6.46 s and 11 500-12 000 ft; Bowshock on RASAero II's six-point `P9381` entry peaks at 7.36 s and 13 200 ft at the same speed (3 201 ft/s). From 1 to 5 s the traces gain 577 ft/s each second, the model 544 (6 % less). At 0.5 s the traces read 317-409 ft/s where the model, ramping from zero to the entry's first point at 0.25 s, has 169 and a held first point would give about 290 `[INFERENCE: own arithmetic]`: the traces are ahead of either, so their time origin is early by a few tenths of a second and **they cannot tell the ramp from a step**. What they do say: the entry is late and low in the middle of the burn, i.e. a coarse curve, and the start convention (worth 5 % of apogee, `docs/research/supersonic-flight-diagnosis.md`) is inside what the entry's shape already costs. Not changed: an implicit first point at zero is the RASP convention.
* **Coast Cd** (burnout mass 50.04 kg, the 6 in body's area, the new atmosphere at the fixture's site; the day's sounding is not published, and the Reno soundings of another Black Rock day change the values by under 1 % above Mach 2):

| s | Mach | Re/m | Cd accelerometer 1 | 2 | mean | Bowshock 20 um | Bowshock, no guides | RASAero II (sea-level table) | measured / Bowshock | / RASAero II |
|---|---|---|---|---|---|---|---|---|---|---|
| 8.0-9.0 | 2.78 | 3.33e+07 | 0.463 | 0.487 | 0.475 | 0.367 | 0.306 | 0.531 | 1.29 | 0.89 |
| 8.5-9.5 | 2.72 | 3.13e+07 | 0.477 | 0.502 | 0.490 | 0.373 | 0.313 | 0.537 | 1.31 | 0.91 |
| 9-10 | 2.67 | 2.95e+07 | 0.503 | 0.494 | 0.498 | 0.380 | 0.319 | 0.543 | 1.31 | 0.92 |
| 9.5-10.5 | 2.62 | 2.81e+07 | 0.484 | 0.490 | 0.487 | 0.385 | 0.324 | 0.548 | 1.26 | 0.89 |
| 10-12 | 2.53 | 2.51e+07 | 0.505 | 0.527 | 0.516 | 0.396 | 0.334 | 0.557 | 1.30 | 0.93 |
| 11-13 | 2.45 | 2.25e+07 | 0.545 | 0.546 | 0.546 | 0.407 | 0.345 | 0.567 | 1.34 | 0.96 |
| 12-14 | 2.37 | 2.03e+07 | 0.521 | 0.563 | 0.542 | 0.417 | 0.356 | 0.577 | 1.30 | 0.94 |
| 13-15 | 2.30 | 1.82e+07 | 0.553 | 0.545 | 0.549 | 0.429 | 0.367 | 0.586 | 1.28 | 0.94 |
| 14-16 | 2.21 | 1.59e+07 | 0.581 | 0.611 | 0.596 | 0.443 | 0.381 | 0.597 | 1.35 | 1.00 |
| 15-18 | 2.09 | 1.29e+07 | 0.588 | 0.622 | 0.605 | 0.464 | 0.403 | 0.614 | 1.30 | 0.98 |
| 17-20 | 1.95 | 9.96e+06 | 0.625 | 0.648 | 0.637 | 0.492 | 0.430 | 0.638 | 1.29 | 1.00 |
| 19-22 | 1.83 | 7.91e+06 | 0.620 | 0.668 | 0.644 | 0.520 | 0.455 | 0.660 | 1.24 | 0.97 |
| 21-25 | 1.70 | 5.97e+06 | 0.695 | 0.709 | 0.702 | 0.555 | 0.486 | 0.692 | 1.26 | 1.01 |
| 24-28 | 1.55 | 4.34e+06 | 0.776 | 0.801 | 0.789 | 0.602 | 0.529 | 0.740 | 1.31 | 1.07 |
| 27-32 | 1.39 | 3.10e+06 | 0.781 | 0.787 | 0.784 | 0.664 | 0.587 | 0.802 | 1.18 | 0.98 |

  The two instruments agree within 0.05 in every window. The ratio to Bowshock is 1.24-1.35 from Mach 2.8 to 1.55 (1.18 at Mach 1.4): a constant factor, not a Mach-dependent term.
* **Coast from the traces' state at 8 s**: Bowshock 99 400 and 92 700 ft from the two traces, against about 88 000 and 82 000 on the page's altitude plot (published mean 85 067): **+13 %**. Bowshock's drag times 1.3: 87 400 and 81 400 ft, and its speed then follows trace 1 within 1 % from 10 to 30 s. RASAero II's table: 85 400 and 79 700 ft (-3 %).
* **What the excess could be.** Put on the two guides alone it needs 2.4 to 3.4 on their frontal area (Bowshock 0.85, RASAero II 2.8). A mass error would need the burnt-out rocket 23 % lighter than the launch weight less the propellant; a finish effect is excluded above Mach 2 in Bowshock's roughness law but not in RASAero II's. What the guides were, the finish and any camera or antenna are not published.

### 4.4 Rail guides (RASAero II 2.6-3.4 times Bowshock)

| evidence | says |
|---|---|
| Proteus 6's coast (one flight, guide hardware unknown) | 2.4-3.4 on the frontal area if the whole excess is the guides: RASAero II's value |
| Qu8k | no guides; with the file's guide Bowshock would be 3 % low and RASAero II is 11.5 % low from the recorded state |
| published protuberance drag (Hoerner ch. III, V; Gowen & Perkins NACA TN 2960; Stallings, Lamb & Howell NASA TN D-7369: 0.2-0.9 on the frontal area at Mach 2.3-4.6) | Bowshock's 0.85 is at the top of it; a blunt face in the free stream is 1.7-1.9 at Mach 2-3 `[INFERENCE: stagnation plus base pressure]`, still below 2.8 |
| the 13 subsonic RASAero II flights with a recorded launch weight | Bowshock 5.2 % / +0.2 %, RASAero II 5.4 % / +1.4 % as published and low on the altimeter's datum (`docs/accuracy.md` section 4): no room for three times the guide drag below Mach 1 |
| the supersonic flights with guides after entry 23: Kinsel +1.9 %, Torrent +11.1 %, Proteus 6 +19.4 % | all high, in the order of guide area over reference area (0.034, 0.028, 0.074) only loosely |

**Not changed.** One flight wants it, the hardware is unknown, and nothing published supports the coefficient.

*Added with changelog 28.* The measurement this section lacked exists: Gaudet & Winter, RAE Technical Memorandum Aero 1538 (1973), cylinders of 1 to 20 diameters standing on a balance in the wall of the RAE 8 ft tunnel under its turbulent boundary layer at Mach 0.2 to 2.8 (registry `gaudet-winter-rae-tm1538-cylinders`). On the frontal area and the free stream's dynamic pressure, Mach 1.4 / 2.2 / 2.8: the infinite cylinder 1.45 / 1.30 / 1.23, a cylinder as tall as the layer 1.12 / 0.94 / 0.83, half the layer about 0.8 / 0.72 / 0.60. Bowshock's 0.8-0.9 on Proteus 6's guides (0.5-0.6 of the layer) was within 10 % of that; RASAero II's 2.8-3.1 is 2.2 times the infinite cylinder. The rail-guide term is no longer a candidate for Proteus 6's coast excess.

### 4.5 The other terms

* **Clean rocket, Mach 2-2.8.** Qu8k is the only measured total without guides: Bowshock +0.6 % on average, RASAero II without its guides +2 to +16 % (0.325-0.416 against 0.318-0.358). The fin friction-like term and the base level, where RASAero II is higher, are inside that total; so is its lower forebody. **Bowshock, on this one rocket.**
* **Fin wave drag behind a subsonic leading edge.** RASAero II charges none; linear theory gives a swept fin less than the two-dimensional value there, not zero. For it: FMJ BALLS 005 (-6.3 %), FMJ Black Rock 6 (-0.8 %), Kline-Rogers (-12.6 %; -4 % at RASAero II's smooth setting), three optical tracks of rockets with 63-degree plate fins and no guides, all low in Bowshock, with 0.10-0.13 of Cd in this term at Mach 1.5-2. Against it: sweep-relief variants made the registry's holdout CD worse (entry 12: rms z 6.26 -> 6.49-7.43), and `rm10-naca-tn3320` (60-degree fins) is already 14-24 % low. **Decided after this note (entry 27): neither Bowshock's full plateau nor RASAero II's none; 13-66 % of the plateau below the sonic leading edge, from wing-alone tunnel data (`swept-fins.md`). Parallelogram fins (RM-10) keep the old rule.**
* **Base drag above Mach 2.5.** RASAero II 30-50 % above the Aeroprediction mean curve Bowshock uses. Qu8k's total at Mach 2.4-2.8 would be 0.02 higher with it; the measurement is 0.01-0.04 above Bowshock at Mach 2.6-2.8 and at or below it under Mach 2.4. No finned-body base pressure above Mach 2.5 is in the registry. **Undecided; within the Qu8k uncertainty either way.**
* **Roughness at Mach 3.** RASAero II keeps +10-14 % for 30 um; Bowshock fades it with the wall density (Goddard). Don't Debate This (Mach 3.1, training, +4.6 %) and the FMJ flights leave no room for it at the 20 um default. **Bowshock's fade stands.**
* **Bare body** (nose, friction, base): -5 to +11 %, RASAero II higher on six of eight. Nothing to decide.

### 4.6 RASAero II's own flights and its atmosphere

RASAero II's flight of an example file was run at four site temperatures (everything else as the file; `drive.py`, the Flight grid), and Bowshock was flown on RASAero II's whole power-off table of the same rocket (`supersonic_gap fly --ras --table ... --temp-f`):

| Don't Debate This, site 3 750 ft | 20 F | 46 F (the ISA's) | 80 F (the file) | 110 F |
|---|---|---|---|---|
| RASAero II: apogee ft, peak ft/s, s | 55 508, 3 431, 51.5 | 58 529, 3 447, 53.4 | 62 238, 3 468, 55.7 | 65 299, 3 484, 57.6 |
| Bowshock on RASAero II's table, hydrostatic atmosphere | 57 845, 3 398, 53.6 | 57 527, 3 408, 53.3 | 57 192, 3 421, 52.9 | 56 962, 3 431, 52.6 |
| Bowshock's own drag: now; before entry 23 | 61 246 | 60 640; 60 640 | 59 961; 63 628 | 59 452 |
| Qu8k (RASAero II's file and motor entry): apogee ft | 104 099 | 111 302 | 119 684 | 126 220 |

* **At the ISA temperature the two flight models agree**: Bowshock on RASAero II's table is 1.7 % below RASAero II's own flight (peak speed 1.1 %, time 0.1 s). The integrators, the thrust with altitude and the power-on drag are not where the programs differ.
* **RASAero II's apogee rises 6.3 % (Don't Debate This) and 7.5 % (Qu8k) from the ISA temperature to 80 F** and 18-21 % from 20 F to 110 F. A hydrostatic column moves the same flight by -0.6 % and -1.5 %. `[INFERENCE]` RASAero II thins the air at every height on a warm day, as Bowshock did before entry 23 (+4.9 % for the same step). Its apogees of the seven supersonic flights that climb above 20 000 ft (all at 80 F) are `[INFERENCE]` 6-8 % higher than its own drag gives in a hydrostatic column: Bowshock on RASAero II's table lands 4-11 % below RASAero II's flight on every one of them (the walk above). Its higher drag and its thinner air offset each other.
* With that taken out `[INFERENCE: RASAero II's apogee times the ratio of its ISA-temperature flight to its 80 F flight, 0.94 for Don't Debate This and 0.93 for Qu8k]` its Don't Debate This would read +3.5 % instead of +10.1 %, its Qu8k -11 % instead of -4.3 %.
* RASAero II's apogees are geometric. The scorecard reads Bowshock's apogee through a barometric altimeter where the measurement is one (Don't Debate This, Torrent, Kinsel's other instruments); the optical tracks, the GPS and the accelerometer integrals are geometric on both sides.

## 5. Gates

`scorecard`, `--calibrate`, `--level3` with `BOWSHOCK_RASP_ENG`. "HEAD" is `45b9b0d`. Flights: mean |error| / bias, % of the measured apogee.

| | HEAD | + atmosphere (entry 23) | + Qu8k fixture and the two folders (entry 24) |
|---|---|---|---|
| registry, every point evaluated before (3 462) | | identical | identical |
| registry CD, training: rms z (n) | 5.587 (653) | 5.587 | 5.530 (670) |
| registry CD, holdout: rms z (n) | 6.185 (377) | 6.185 | 6.185 |
| CD0 training by band (n: rms z): supersonic; high | 130: 3.994; 25: 9.542 | the same | 141: 3.890; 31: 8.662 |
| every other headline and band (CNa, Xcp, CD_nose, Cmq, Clp; holdout CD0 and CA by band) | | identical | identical |
| new: `qu8k-deville-2011-coast` CD0, 9 rows: rms z; mean error; bias | | | 1.47; 7.3 %; +0.002 |
| new: `proteus-6-coast` CD0, 8 rows: rms z; mean error; bias | | | 3.35; 22.4 %; -0.131 |
| CD0 LOCO rms (log), `--calibrate` | 0.2107 | 0.2107 | 0.2091 (re-fitted for the folders: 31 configurations, 1 256 observations) |
| flights, holdout, all (22) | 10.13 / +7.73 (worst 30.0) | 9.53 / +6.56 (worst 25.2) | 8.93 / +5.08 (worst 25.2) |
| flights, holdout, subsonic (9) | 8.25 / +7.09 (worst 25.3) | 8.28 / +7.13 (worst 25.2) | 8.28 / +7.13 (worst 25.2) |
| flights, holdout, transonic (7) | 9.98 / +7.71 (worst 23.3) | 10.17 / +7.95 (worst 23.4) | 10.17 / +7.95 (worst 23.4) |
| flights, holdout, supersonic (4) | 5.81 / -0.80 (worst 10.2) | 5.39 / -4.44 (worst 12.6) | 5.39 / -4.44 (worst 12.6) |
| flights, holdout, high (2) | 27.71 / +27.71 (worst 30.0) | 21.17 / +21.17 (worst 22.9) | 14.53 / +4.91 (worst 19.4) |
| flights, holdout, recorded launch weight (15) | 8.45 / +4.93 (worst 30.0) | 7.48 / +3.13 (worst 22.9) | 6.60 / +0.96 (worst 19.4) |
| flights, holdout, peak Mach >= 1.2 (6) | 13.11 / +8.71 (worst 30.0) | 10.65 / +4.10 (worst 22.9) | 8.44 / -1.32 (worst 19.4) |
| flights, holdout, peak Mach < 1.2 (16) | 9.01 / +7.36 (worst 25.3) | 9.11 / +7.49 (worst 25.2) | 9.11 / +7.49 (worst 25.2) |
| flights, training, all (20) | 6.54 / +4.45 (worst 19.4) | 6.20 / +4.21 (worst 19.3) | 6.20 / +4.21 (worst 19.3) |
| flights, training, subsonic (3) | 6.19 / -6.19 (worst 15.1) | 5.98 / -5.96 (worst 14.9) | 5.98 / -5.96 (worst 14.9) |
| flights, training, transonic (8) | 7.48 / +7.41 (worst 19.4) | 6.78 / +6.78 (worst 19.3) | 6.78 / +6.78 (worst 19.3) |
| flights, training, supersonic (8) | 5.95 / +5.44 (worst 13.6) | 5.91 / +5.40 (worst 13.6) | 5.91 / +5.40 (worst 13.6) |
| flights, training, high (1) | 4.71 / +4.71 (worst 4.7) | 4.61 / +4.61 (worst 4.6) | 4.61 / +4.61 (worst 4.6) |
| flights, training, recorded launch weight (6) | 5.76 / -0.53 (worst 15.1) | 5.61 / -0.36 (worst 14.9) | 5.61 / -0.36 (worst 14.9) |
| flights, training, peak Mach >= 1.2 (9) | 5.81 / +5.36 (worst 13.6) | 5.76 / +5.31 (worst 13.6) | 5.76 / +5.31 (worst 13.6) |
| flights, training, peak Mach < 1.2 (11) | 7.13 / +3.70 (worst 19.4) | 6.56 / +3.30 (worst 19.3) | 6.56 / +3.30 (worst 19.3) |
| peak speed, holdout (4); training (7) | 7.00 / +6.19; 3.80 / +2.30 | 6.85 / +6.03; 3.78 / +2.26 | the same (Qu8k's is not scored) |
| time to apogee, training (11; no gate) | 2.33 / -0.27 | 2.45 / -1.01 | the same |
| apogee intervals with the aero model form, inside 68 / 90 % (36 flights; holdout 16; Qu8k is not among them) | 0.81 / 0.94; 0.69 / 0.88 | | 0.81 / 0.94; 0.69 / 0.88 |

Supersonic flights one by one (apogee error %):

| flight | split | peak Mach | HEAD | atmosphere | + Qu8k fixture |
|---|---|---|---|---|---|
| qu8k | holdout | 3.61 | +30.0 | +22.9 | -9.6 |
| dont-debate-this | training | 3.10 | +4.7 | +4.6 | +4.6 |
| proteus-6 | holdout | 2.96 | +25.5 | +19.4 | +19.4 |
| fmj-black-rock-6 | holdout | 2.45 | +2.6 | -0.8 | -0.8 |
| fmj-balls-005 | holdout | 2.29 | -3.0 | -6.3 | -6.3 |
| kinsel-a601 | holdout | 2.08 | +7.4 | +1.9 | +1.9 |
| kline-rogers-l500 | holdout | 1.83 | -10.2 | -12.6 | -12.6 |
| hmc-e190-j825r | training | 1.54 | +7.5 | +7.4 | +7.4 |
| hmc-e190-j510w | training | 1.53 | +1.4 | +1.1 | +1.1 |
| wildhorn-euroc22 | training | 1.53 | -2.0 | -2.0 | -2.0 |
| hmc-e190-j570w | training | 1.43 | +13.6 | +13.6 | +13.6 |
| hmc-e190-j394 | training | 1.38 | +1.3 | +1.3 | +1.3 |
| torrent | training | 1.27 | +11.0 | +11.1 | +11.1 |
| hmc-e190-j354 | training | 1.23 | +3.6 | +3.5 | +3.5 |
| hmc-e190-j500g | training | 1.21 | +7.2 | +7.2 | +7.2 |

**Subsonic is not broken**: the registry is identical; flights below Mach 1.2 move by +0.10 (holdout) and -0.57 (training) of mean error. The holdout was evaluated with each step as the scorecard prints both splits in one run: three looks (atmosphere; fixture; folders), all reported here.

### 5.1 After integration on `6ce909e`, and the clean test of the atmosphere

Fourteen holdout flights (`vk-*`, `bdale-*`, `ncsu-*`, `toledo-*`; changelog entry 22) entered the repository after the patch of this study was delivered. The atmosphere change and its fade were decided before they existed there, and this study never saw them or their scores. They were run **once** with the atmosphere change alone (nothing else touches them): the clean evaluation of entry 23. Flights, apogee, mean |error| / bias %:

| set | before | + atmosphere (entry 23) | + Qu8k fixture, folders, re-fit (entry 24) |
|---|---|---|---|
| **the 14 new holdout flights (clean test)** | 15.48 / +15.11 | **15.26 / +14.88** | the same |
| of them, the 9 whose site is 10 K or more above the ISA; the other 5 | 15.74 / +15.74; 15.01 / +13.99 | 15.41 / +15.41; 14.97 / +13.93 | the same |
| holdout, all (36) | 12.21 / +10.60 | 11.76 / +9.80 | **11.39 / +8.90** |
| holdout, the 22 earlier flights | 10.13 / +7.73 | 9.53 / +6.56 | 8.93 / +5.08 |
| holdout, recorded launch weight (28) | 11.76 / +9.69 | 11.13 / +8.61 | 10.66 / +7.45 |
| holdout, peak Mach from 1.2 (7) | 13.86 / +10.09 | 11.65 / +6.03 | 9.75 / +1.38 |
| holdout, peak Mach below 1.2 (29) | 11.81 / +10.72 | 11.78 / +10.71 | the same |
| training (20) | 6.48 / +4.59 | 6.14 / +4.35 | the same |
| training, peak Mach below 1.2 (11); from 1.2 (9) | 7.13 / +3.70; 5.68 / +5.68 | 6.56 / +3.30; 5.62 / +5.62 | the same |
| peak speed, holdout (9); training (7) | 9.85 / +9.49; 3.61 / +2.49 | 9.73 / +9.37; 3.59 / +2.45 | the same |
| apogee intervals with the aero model form, inside 68 / 90 % (50 flights; holdout 30) | 0.72 / 0.88; 0.60 / 0.80 | | 0.72 / 0.88; 0.60 / 0.80 |

Eight of the fourteen move toward the measurement (by up to 1.0 point), five away (by up to 0.5), one not at all; the per-flight table is in changelog entry 23. The change is confirmed in sign and is small there, as the soundings say it should be for flights that stay below 15 000 ft above the pad (thirteen of the fourteen); the one high flight (`bdale-arcas-airfest-2023`, 36 600 ft, Mach 2.55, +18.4 -> +17.6 %) joins the Mach-above-2.5 band, which is now 24.6 -> 15.6 % on three flights. The +15 % of the new batch is not the atmosphere. The registry numbers of section 5 are unchanged by the integration (training CD 5.587 -> 5.530, holdout 6.185, CD0 LOCO 0.2107 -> 0.2091).

## 6. Undecided, and the measurement that would settle it

| open | what would settle it |
|---|---|
| Rail-guide and rail-button drag above Mach 1 (Proteus 6 wants 2.4-3.4 on the frontal area, Bowshock has 0.85, nothing published is above 1.9) | **settled for cylinders by RAE TM Aero 1538 (changelog 28): 0.6-1.3, the infinite cylinder 1.2-1.5.** Still open: what Proteus 6's guides were (a photograph, the builder), and the drag of a block-shaped guide |
| Qu8k's accelerometer offset (0.08 g; the published apogee is 8 % above the offset-free one) | the time of apogee from the on-board video (85 s against 91 s), or the record of the second instrument if there was one |
| Fin wave drag of a swept plate fin below its sonic-leading-edge Mach number (settled for delta-like fins by entry 27; still open for plates and parallelograms) | fins-on less fins-off drag of a 60-70 degree bevelled plate fin at Mach 1.2-2 (a tunnel report), or a coast record of an FMJ-like rocket |
| Friction on a wall colder than the recovery temperature (Qu8k's measured Cd is 13 % above the model at Mach 2.8 just after burnout and equal at Mach 2.4) | a skin-temperature log; then Sommer & Short's reference-temperature law (NACA TN 3391) with the wall temperature as an input |
| Base drag of a finned body above Mach 2.5 (RASAero II 30-50 % above the mean curve) | base pressures of a finned body at Mach 2.5-4, flight Reynolds numbers |
| Proteus 6's day (density within 4 %), its motor's thrust history, its finish | the ARTS files (speed and height against time), the flight date |
| Torrent's fin-can step (absent from the fixture; RASAero II's 0.2 is above a stagnation pressure) | put the 1/16 in step in the fixture once the mesher takes it; forward-facing-step drag at Mach 1-1.3 is published (Hoerner ch. XVI) |
| RASAero II's atmosphere aloft | its flight-data export against height (not driven here) |

## 7. Reproduce

```sh
export BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng"                       # the pending fixtures other than qu8k
tools/supersonic-gap/run.sh /tmp/w                                                     # Bowshock's side; terms, walk, Qu8k and Proteus 6 reductions -> /tmp/w/supersonic-gap-tables.md
python3 tools/supersonic-gap/atmosphere_soundings.py fetch /tmp/igra && python3 tools/supersonic-gap/atmosphere_soundings.py score /tmp/igra   # 660 MB of downloads
python3 tools/supersonic-gap/qu8k_reduce.py /tmp/w --write-eng /tmp/w/qu8k.eng --write-registry /tmp/w/qu8k-coast.csv   # compare: flights/motors/qu8k-flight-accelerometer.eng (data lines), qu8k-deville-2011-coast/data.csv
python3 tools/supersonic-gap/proteus6_reduce.py /tmp/w --write-registry /tmp/w/proteus-coast.csv                              # compare: proteus-6-coast/data.csv
cargo run --release -p bowshock-sim --example scorecard -- --no-docs --compare old.json
# RASAero II's tables again: tools/compare-rasaero/vm/README.md, "Supersonic fixtures"
```

The thrust file and the Qu8k folder depend on Bowshock's own drag (the power-on drag of the reduction, 13 % of the impulse; the late-coast drag in the offset): after a drag change they move by a fraction of that change (the thrust by 0.1 N after the re-fit of section 5) and can be written again.

## 8. Limits and disclosures

* **Holdout flights were diagnosed.** Qu8k and Proteus 6 are holdout flights; their flight records were reduced, compared with the model term by term and with RASAero II, and Qu8k's fixture was corrected from its own record (the motor, the guide). No model term was fitted to either. They stay holdout, like Kinsel A-601 after entry 12, and are no longer blind. The two coast datasets made from them are training.
* The holdout flight score was seen at each of the three steps of section 5.
* **Qu8k's thrust is reduced with Bowshock's drag** and its peak speed is therefore reproduced by construction (not scored). The offset is an inference; the scored apogee is the published one.
* Qu8k's burnout mass is the example file's launch weight less the report's propellant (the builder's page says 320 lb at liftoff: +3.4 % on the burnout mass and on the measured Cd). The radiosondes are 150 km from the playa.
* Proteus 6's traces are read off a 792 px plot (10 ft/s and 0.1 s per pixel); its day's air, guide hardware and finish are unknown.
* RASAero II's terms are differences of its tables at sea level; its base split above Mach 2 is doubtful; its rules were inferred, not read.
* The fade of the temperature offset is a fit of form to 1 534 US soundings (eight stations, four months, ten years); no tropical, polar or high-mountain station.
* Not run: `--sealed`, `--calibrate-holdout`. Not done: a wave-drag sweep relief, a cold-wall friction law, any change to rail-button drag.
