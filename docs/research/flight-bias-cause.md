# Why Bowshock over-predicts real flights: boost against coast, the candidates, and what to change

Made at HEAD `5384615` in a scratch worktree; the two data corrections of section 5 were merged in commit `27344c6` (`docs/aero-changelog.md` entry 19 is the decision record). `--sealed` was never run.
The analysis scripts and the intermediate tables were scratch work and are **not kept in the repository**: the numbers of sections 2-4 (the boost/coast split, `I/m`, the coast `CdA/m`) cannot be reproduced from it; the scorecard numbers of section 5 can (section 7).
`[INFERENCE]` marks a conclusion that is not a direct reading of a table.

## 1. Answer

**Read this first.** This analysis is a lead, not a verdict. Its boost/coast split is weak (item 1), cannot be reproduced from the repository, and was followed by a second reduction (`docs/research/base-drag.md`, `docs/aero-changelog.md` entry 20) that changed two of its coast numbers: the weighed Adventurer's coast ratio is 1.00, 1.00, 0.95, 0.89 there (1.01-1.02 here), and the E190 coast cannot be reduced to better than ±20 %.

1. **The boost is short of impulse per unit mass on most logged flights; whether the coast drag is also low is open.** On the 21 flights that have a flight log the apogee is +8.8 % high on average; the part made up to the handover point is +10.9 % and the part made after it is −1.9 % (table of section 3), the boost part the larger on 17 of the 21. **The split is weaker than that sentence:**
   * only six rows use unadjusted inertial data (the four 2022 Adventurer flights, Hyperion, Prometheus): there the split is **+8.8 % / −1.4 %**; eight rows use an accelerometer closed with a fitted offset (E190 and the 2021 Adventurer flights, "good to about ±5 % in `I/m`"), four are UND barometer rows (the "least reliable", one of them +46.1 / −18.7), and the rest are two other barometer rows;
   * on 9 of the 18 rows that have both a coast part and a measured coast `CdA/m` the two disagree in sign (a negative coast part with a measured drag above the model: Hyperion and six E190 rows);
   * the split is not reproducible (scratch scripts, not kept).
2. **Against the headline model** (20 µm, the fixture's mass), the measured coast drag is 1-2 % high on the straight Adventurer flights (1.00, 1.00, 0.95, 0.89 after the second reduction), about 10 % high on Hyperion (`CdA/m` 1.10), 9-34 % high on the E190 (1.09-1.34 here, ±20 % there), 28 % high on Itzamna, and 5-17 % *low* on Prometheus (0.83 at the fixture's mass, 0.95 at its sourced mass). At the same mass and finish Bowshock's coast drag is below RASAero II's and OpenRocket's on all seven `.ork` flights (`docs/flight-comparison.md` §2.2, §3). **A mass error is shared by the three programs and cannot explain the gap between them; whether Bowshock's drag is also low is not decided by these logs.**
3. **What the boost is short of is impulse per unit mass** (mass or delivered impulse). Measured burnout speed is below Bowshock's by 1–5 % on the one airframe whose mass was weighed (HMC Adventurer, the 5 flights on current motor files) and by 8–26 % on the rockets whose flown mass is not recorded or is doubtful (Hyperion, Prometheus, HMC E190, three of the four UND flights). Drag during the burn is 4–17 % of the motor's impulse on these flights (27 % on the long-burn J150), so no plausible boost-only drag error makes an 8–20 % shortfall; only mass or thrust can. Flight data cannot separate the two.
4. **The bias sits in particular flights** (scorecard errors at `27344c6`):

   | group | flights | bias | share of the summed error |
   |---|---|---|---|
   | student and course flights with logs (7 `.ork` holdout, 13 HMC + Wildhorn training) | 21 | +9.6 % | 67 % |
   | Proteus 6 and Qu8k (the open high-Mach coast item, `docs/research/supersonic-flight-diagnosis.md` §10.4) | 2 | +27.7 % | 18 % |
   | every other flight (RASAero II collection, launch weights recorded by the flyer) | 19 | +2.4 % | 15 % |

5. **Causes found, in order of the apogee they carry:**
   - **Flown mass above the fixture's** on the `.ork` flights: sourced for Prometheus (+2.18 kg, +11.8 % of launch mass), unrecorded for Hyperion and UND. *Mass is the same in all three programs of `docs/flight-comparison.md` and so cannot be what separates them.*
   - **One obsolete motor file**: the bundled AeroTech J570W is the 1998 test (1033.8 N·s); the motor was re-certified in 2003 at 973.1 N·s. Four flights use it (+19.2, +20.0, +8.8, +4.1 %). Fixed in entry 19.
   - **Trajectories the scorecard does not fly**: Itzamna's logged tilt at burnout is 38° (Bowshock: 13°); the source says both 2021 Adventurer flights "weathercocked a fair amount"; the 11 Jun 2022 flight arced 1.1 km downrange.
   - **Delivered impulse about 2 % below the certified value** on the weighed airframe (0.978 ± 0.008, 6 flights), inside the published range (0 to −4 %).
   - What is left on the three straight 2022 flights of the weighed airframe after the motor-file correction is **+2.3, +3.0 and +5.9 %** (mean +3.7 %); the −2 % impulse and a coast drag 1–2 % low are of that size. **The 13 flights of the weighed Harvey Mudd rockets still read +7.1 % / +7.1 %** (E190 mean +7.6 %, Adventurer +6.6 %).
6. **Not shown to be causes:** the barometric altimeter *as a source of over-prediction* (the scorecard's conversion with sun-heated bay temperatures is 4-5 % too large on Hyperion, Prometheus and Itzamna, so their scored errors are too *small* by about 4 points; section 4.4), the rail exit, thrust-curve shape and ignition delay. The 20 µm finish and an excrescence drag in the boost were tested on the weighed airframe only (sections 4.5, 4.6); candidates that remain open for the `.ork` flights are in `docs/research/base-drag.md` section 8 and `docs/accuracy.md` section 7.
7. **Changes made** (data corrections, no fitted number): fly every catalogue curve at its certified impulse; fly Prometheus at its sourced mass. Effect: apogee holdout 10.5 % / +8.5 % → **10.2 % / +8.1 %**, training 7.1 % / +5.8 % → **6.4 % / +4.5 %**; peak speed holdout 9.1 % / +4.9 % → **8.1 % / +3.8 %**, training 4.6 % / +3.1 % → **3.8 % / +2.3 %**.
8. **A global impulse factor does not pass.** Fitted on the training flights it is 0.975; leaving one airframe out it helps 4 airframes of 9 and makes the airframe-weighted error worse (6.05 % against 5.53 %). It was not made. Evaluated once on the holdout: 10.2 % / +8.1 % → 8.3 % / +4.5 % (section 5.3).

**Reading for the scorecard.** The remaining holdout excess is concentrated in the seven `.ork` flights (12.8 % / +12.7 % after entry 20), where OpenRocket reads 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % on the same fixtures and masses: unreliable fixtures do not explain why Bowshock is the furthest of the three. The flights with a recorded launch weight are reported beside the all-flight headline; the weighed Harvey Mudd flights, which are not in that group, are +7.1 % high.

## 2. Method

For each fixture a scratch example (`phases`, not kept) wrote Bowshock's trajectory as the scorecard flies it (headline finish, catalogue motor,
fixture site) and the apogee with thrust ×0.95, dry mass ×1.05 and Cd ×1.10. The logs are those of `tools/flight-comparison/coast-logs/fetch-logs.sh` plus the
HMC course logs (Raven, Teensy and AIM XTRA files of <https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html>) and the EPFL AltiMAX file.

- **Handover state.** Where the flight has a usable accelerometer or inertial velocity, the handover is 0.5 s after the measured peak speed: speed and height
  come from the integrated axial acceleration (the Blue Raven's own inertial velocity for Hyperion). Where only a barometer is usable, the handover is the first
  time both the model's and the measured Mach number are below 0.8, plus 0.7 s, and the state comes from a fit of the coast to the barometric height.
- **Split.** *Coast part* = (apogee of a coast started from the measured handover state with Bowshock's coast Cd(Mach) and burnout mass) − (measured apogee).
  *Boost part* = (Bowshock's apogee) − (that coast apogee). Both in percent of the measured apogee; they add to the total. The coast replay started from
  Bowshock's own handover state reproduces Bowshock's apogee to 0.0–0.1 % (−1.6 % Prometheus, −6 % J150).
- **I/m ratio**: ∫(measured proper acceleration + drag/mass) dt over the burn, divided by Bowshock's ∫thrust/mass dt. It is the delivered impulse over the
  flown mass, relative to the fixture's. Flight data cannot separate a mass error from an impulse error; outside evidence has to.
- **Coast CdA/m ratio**: measured drag deceleration over ½ρV² against Bowshock's at the same Mach number (inertial flights, Mach 0.5–0.9), or the factor on the
  coast Cd that the barometric fit wants.
- Heights are geometric: barometric heights are converted with the fixture's site temperature, as the scorecard does in the other direction.

**What the instruments can and cannot do (checked, and it changed the method twice):**

- **Barometers read low in the boost and early coast of the large rockets.** Hyperion: barometer 125 m against 211 m inertial at 2 s, 279 against 455 m at 3 s,
  equal again by 8 s. A coast fit that starts 1–2 s after burnout is therefore wrong (it gave a coast factor of 1.76 for Hyperion, where the inertial data give
  1.10). The peak speeds the UND fixtures store are barometer derivatives taken during that lag (893 ft/s at 3.9 s for a motor that burns out at 3.24 s) and are
  not measurements of the peak; they are 4 of the 8 holdout peak-speed points.
- **Accelerometers were checked by closing the velocity budget**: ∫(proper acceleration − g sin γ) dt from liftoff to the barometric apogee must be zero.
  It closes to ±1 m/s on three of the four 2022 Teensy flights and −11 m/s on the one that arced, and Hyperion's inertial apogee (2912 m) is within 1 % of the
  GPS (2940 m), Prometheus' (4121 m) within 0.3 % of its GPS (4132 m). It does **not** close on the E190 flights (−26 to −50 m/s with the AIM XTRA, worse with the Raven, whose
  boost readings are 15–19 % below the XTRA's on the same flight) or on the two 2021 Raven flights (+8, +29 m/s). For those the table uses the XTRA (Raven for
  2021) with a constant offset chosen to close the budget (−0.12 to −0.20 g on the E190); treating the error as a scale factor instead overshoots the measured
  apogee by 15–18 %, so the offset is the better reading. **The E190 numbers are good to about ±5 % in I/m, not better.** The fixtures' note that the Raven
  integral "is not a measurement of the peak" is confirmed.
- Itzamna's IMU integral does not close at all (38° tilt, axis unknown); it is treated as barometer-only.

## 3. The split, flight by flight

Scorecard error = Bowshock as the altimeter reads it against the fixture's measured apogee (`docs/validation.md`). "Geometric" is the same comparison after
converting the log to geometric height; the split is of that number.

| flight | split | scorecard error % | geometric % | boost part | coast part | peak speed, measured / Bowshock m/s | Bowshock high by | I/m, measured / modelled | coast CdA/m, measured / modelled | method |
|---|---|---|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | training | +3.0 | +1.4 | +1.0 | +0.4 | 356 / 363 | +1.8 % | 0.99 | 1.02 | inertial |
| hmc-adventurer-2022-j825r | training | +4.5 | +3.6 | +1.5 | +2.1 | 334 / 341 | +1.9 % | 0.98 | 1.01 | inertial |
| hmc-adventurer-2022-j570w | training | +8.8 | +10.1 | +9.7 | +0.4 | 305 / 341 | +11.6 % | 0.91 | 0.93 | inertial |
| hmc-adventurer-2022-j530-b (arced) | training | +8.2 | +7.3 | +4.3 | +3.1 | 344 / 363 | +5.5 % | 0.96 | 0.86 | inertial |
| hmc-adventurer-j510w (2021) | training | +3.8 | +1.4 | −0.1 | +1.5 | 361 / 366 | +1.2 % | 0.99 | 1.12 | inertial, offset closed at apogee |
| hmc-adventurer-j530 (2021, weathercocked) | training | +17.5 | +13.8 | +2.8 | +11.0 | 348 / 361 | +3.7 % | 0.97 | not resolved | inertial, offset closed at apogee |
| hmc-e190-j150 | training | +18.8 | +18.6 | +21.2 | −2.6 | 324 / 364 | +12.3 % | 0.84 | 1.18 | inertial (XTRA), offset closed |
| hmc-e190-j354 | training | +3.6 | +3.3 | +10.3 | −7.0 | 377 / 421 | +11.7 % | 0.88 | 1.13 | inertial (XTRA), offset closed |
| hmc-e190-j394 | training | +1.4 | +1.2 | +6.2 | −5.0 | 437 / 471 | +7.7 % | 0.92 | 1.09 | inertial (XTRA), offset closed |
| hmc-e190-j510w | training | +2.9 | +2.3 | +6.7 | −4.4 | 489 / 544 | +11.2 % | 0.92 | 1.11 | inertial (XTRA), offset closed |
| hmc-e190-j570w | training | +20.0 | +19.9 | +22.0 | −2.1 | 403 / 508 | +26.2 % | 0.77 | 1.34 | inertial (XTRA), offset closed |
| hmc-e190-j825r | training | +6.1 | +5.8 | +12.0 | −6.2 | 457 / 526 | +15.2 % | 0.87 | 1.14 | inertial (XTRA), offset closed |
| hmc-e190-j500g | training | +7.0 | +6.7 | +10.8 | −3.9 | 235 / 272 at 1257 m | +15.8 % | 0.88 | 0.82 | barometer, coast fit below Mach 0.8 |
| wildhorn-euroc22 | training | −2.8 | −3.0 | −3.3 | +0.4 | 160 / 136 at 8418 m | −15.1 % | 1.04 | not resolved | barometer, coast fit below Mach 0.8 |
| hyperion-ii | holdout | +17.2 | +16.9 | +21.2 | −4.4 | 273 / 321 | +17.4 % | 0.83 | 1.10 | inertial (Blue Raven) |
| wert-prometheus-2022 | holdout | +5.3 | +4.8 | +15.0 | −10.1 | 319 / 371 | +16.2 % | 0.87 | 0.83 | inertial (TeleMetrum) |
| itzamna-lonestar-2026 | holdout | +23.1 | +22.9 | +19.7 | +3.3 | 207 / 255 at 1432 m | +22.9 % | 0.87 | 1.28 | barometer, coast fit below Mach 0.8 |
| und-2023-03-05 | holdout | +3.0 | +2.9 | −6.3 | +9.2 | 254 / 240 at 480 m | −5.7 % | 1.05 | 1.32 | barometer, coast fit below Mach 0.8 |
| und-2023-04-02 | holdout | +13.0 | +10.1 | +9.4 | +3.3 | 185 / 201 at 524 m | +8.4 % | 0.94 | 1.21 | barometer, coast fit below Mach 0.8 |
| und-2024-fullscale | holdout | +27.2 | +26.6 | +46.1 | −18.7 | 153 / 189 at 382 m | +23.3 % | 0.86 | 0.36 | barometer, coast fit below Mach 0.8 |
| und-2024-scale | holdout | +9.0 | +8.6 | +19.2 | −10.2 | 50 / 55 at 92 m | +10.1 % | 0.94 | not resolved | barometer, coast fit below Mach 0.8 |

| set | flights | total | boost part | coast part | median I/m |
|---|---|---|---|---|---|
| all | 21 | +8.8 | **+10.9** | **−1.9** | 0.92 |
| inertial | 14 | +7.9 | +9.6 | −1.7 | 0.91 |
| barometer only | 7 | +10.7 | +13.7 | −2.4 | 0.94 |
| holdout | 7 | +13.3 | +17.8 | −3.9 | 0.87 |
| training | 14 | +6.6 | +7.5 | −0.9 | 0.92 |

Reading it:

- **For the barometer-only rows the "boost part" contains the coast above Mach 0.8 too** (the handover is later), and their speeds are vertical speeds compared
  at the same height. On the UND rows the handover is 1 s after burnout, inside the time the barometer still lags on a 6 in rocket (Hyperion's did until 8 s),
  so their split is the least reliable; with a later handover (Mach < 0.6) the UND parts are +0.3/+2.8, +11.0/+1.7, +36.6/−9.3 and +17.3/−8.3 (boost/coast).
  The coast factors of the barometer rows (0.36, 1.32 …) are not drag measurements.
- **A boost part that is positive with a negative coast part is the signature of a rocket heavier than the fixture** (slower off the motor, then coasting
  better than its stated mass allows): Prometheus (+15.0 / −10.1, I/m 0.87 and CdA/m 0.83, both low by the same factor), UND 2024 full-scale, UND 2024 scale,
  and less clearly the E190.
- **The weighed airframe (Adventurer, 2.04 kg measured without motor, GPS apogee, inertial data that close) is the cleanest evidence in the set.** Its
  two straight 2022 flights on current motor files are +1.4 and +3.6 % (geometric) with I/m 0.98–0.99 and coast CdA/m 1.01–1.02. Its J570W flight is 8 points
  worse in the boost only. Of its other three flights, two are the ones the source describes as weathercocked (+1.4 and +13.8 %) and one arced (+7.3 %).
- **J570W stands out on two airframes with two different instruments**: I/m 0.91 on the Adventurer against 0.96–0.99 for its other motors; 0.77 on the E190
  against 0.84–0.92 for its other motors. Both are about 6–12 % below the airframe's other flights, which is the file's +6.2 % and a little more.

## 4. The candidates

### 4.1 Delivered impulse below the catalogue value

**Measured here.** On the Adventurer, I/m relative to the *certified* impulse (file impulse × `listed/integrated`): 0.968 (J570W), 0.986 and 0.957 and 0.975
(J530, three flights), 0.968 (J825R), 1.011 (J510W): **mean 0.978, sample SD 0.019, standard error 0.008** (6 flights, 4 motor types, one airframe whose
motor-less mass was weighed once for both years). Since the same number contains any mass error of that airframe, it is an upper bound on the impulse shortfall
of about 2 %.

**Published.**

- NFPA 1125 certification: the printed total impulse is the mean measured value, with the standard deviation of the firings within 6.7 % of the mean, tested
  at or corrected to sea level and 20 °C ([NFPA 1125 A2021 first revisions, FR-8](https://docinfofiles.nfpa.org/files/AboutTheCodes/1125/1125_A2021_PYR_AAA_FD_FRStatements.pdf)).
- Repeat certification tests: Tripoli Motor Testing re-tested 22 AeroTech H–M motors in 2001–04; the impulse moved by a median **−2.7 %** (−8.5 to +9.5 %,
  SD 4.4 points; one test's scatter 2.5–3.1 %). Independent static firings of H–M motors: median −6.8 % over 11 firings, −3.5 % on the 8 from stands their
  authors did not doubt; none of the stands was calibrated across its range. The compiler's bound is **0 to −4 %** for today's production lots
  ([hpr-lot-impulse.md, fusionspace-eridanus](https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/hpr-lot-impulse.md), which lists the TMT
  letters and theses it read; I did not re-read those primary sources).
- Firing-to-firing scatter inside one certification: σ/mean median 0.63 %, largest 2.9 %, on 28 high-power NAR data sheets; curve files against the catalogue
  impulse over 1,252 high-power files: median +0.01 %, mean +0.32 %, 10th to 90th percentile −1.4 to +1.9 %
  ([apogee-bias.md, same repository](https://github.com/nrdptel/fusionspace-eridanus/blob/main/docs/research/apogee-bias.md) §1).
- Temperature: impulse 0.1–0.8 % per 10 K, warm higher (same note, §1). The flights here were flown at 34–97 °F against a 20 °C test: at most ±1.5 %.

**The catalogue's own files (`data/motors/AUDIT.md`).** Of the flight fixtures' motors only two are on the >3 % list:

| motor | file N·s | certified N·s | file is high by | flights |
|---|---|---|---|---|
| AeroTech J570W | 1033.8 | 973.1 | +6.2 % | byrum, raven, hmc-e190-j570w, hmc-adventurer-2022-j570w |
| AeroTech K550W | 1624.9 | 1539.1 | +5.6 % | ion-drive |

The J570W file says in its own header "converted from TMT test stand data 1998" ([ThrustCurve simfile](https://www.thrustcurve.org/simfiles/5f4294d20002e9000000005d/),
which also shows 1,033.8 against 973.1 N·s); Tripoli's certification letter of 27 Aug 2003 gives the test of 9 Aug 2003: 973.1 N·s, 535.8 g of propellant,
1.91 s ([TMT letter](https://d3l66gvjdr7rqw.cloudfront.net/Templates/170652/myimages/j570w_tra_cert_1642698128979.pdf)). The four flights are from 2007, 2017 and
2022, all after the re-test. The other fixture motors are within ±1.6 % of their listing.

**Size.** Apogee moves 0.7–1.6 % per 1 % of impulse on these flights (1.9 % on the UND subscale; 2.0–2.5 % on Don't Debate This, Proteus 6 and Qu8k). A 2 % shortfall is 1.5–3 % of apogee;
the J570W file is 5.6–6.5 % of apogee on each of its flights.

**Verdict.** Real, and of two kinds: a 6 % data error on one motor (fix it), and a general shortfall of about 2 % that the literature and this airframe both
show but that does not survive leave-one-airframe-out as a global factor (section 5.3).

### 4.2 Flown mass heavier than stated

- **Prometheus, sourced.** The fixture's `.ork` is a RocketSerializer example with a motor-less mass of 11.75 kg. RocketPy's simulation of the same flight,
  made with the team's data, uses 13.93 kg without motor
  ([prometheus_2022_flight_sim.ipynb at d703905](https://github.com/RocketPy-Team/RocketPy/blob/d703905/docs/examples/prometheus_2022_flight_sim.ipynb), `Rocket(mass=13.93)`):
  launch mass 20.65 kg against 18.47 kg. The log agrees: I/m 0.87 measured against 18.47/20.65 = 0.89, and coast CdA/m 0.79–0.90.
- **Hyperion, not sourced.** I/m 0.83 (peak speed 273 m/s against 321). If it is all mass, the rocket flew 4.6 kg (21 %) above the `.ork`'s 22.03 kg; the
  team's own summary says the payload carries ballast "to reach target mass ... subject to change", and the vehicle has air brakes whose state was not logged
  (fixture `confidence_reason`). With that mass the measured coast drag would be 1.33 × Bowshock's at 20 µm, so the two unknowns cannot both be closed.
- **UND, not sourced.** The fixtures already say the flown revision, payload and ballast are unrecorded; the barometer-only I/m is 0.86–1.05.
- **E190, doubtful.** I/m 0.84–0.92 on the five non-J570W inertial flights where the same motor types gave 0.98–0.99 on the Adventurer. The course table gives
  "Mass (no motor) 1081.5 g" with no comment, where every other rocket of the table says "With avionics, but no motor"
  ([HMC flight data page](https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html)). `[INFERENCE]` 0.15–0.3 kg was aboard that the 1081.5 g does not count, or
  the supersonic power-on drag is low (drag is 6–17 % of the impulse during these burns, so a 30 % drag error is worth up to 5 % of I/m); the accelerometer
  uncertainty (±5 %) does not allow more. Because this minimum-diameter rocket is near its optimum mass (apogee −0.4 to −0.6 % per +5 % of dry mass), mass would
  explain its boost/coast pattern but little of its net error.
- **Adventurer**: weighed, and it is the airframe that agrees.
- **Published prior**: finished rockets come out a median +7.4 % heavier than their design files (24 public pairs, interquartile −1.4 to +13.1 %), worth
  2.4–6.7 % of apogee for a file with no weighed override; and Student Launch teams' own predictions run a median +3.4 % high, mean +7.7 % "pulled up by flights
  that weathercocked or flew far heavier than planned" (apogee-bias.md §2 and its student-launch note).
- **Size here**: apogee −0.4 to −5 % per +5 % of dry mass (−8 % on the UND subscale); −1.1 % on Prometheus, −3.3 % on Hyperion, −3.5 to −5.0 % on UND.

**Verdict.** The largest single cause on the seven `.ork` flights (mean +14.0 %), which is why they are `low` confidence. One of them has a source.

### 4.3 Rail exit, launch angle, weathercocking

- Vacuum loss for a tilt θ is 1 − cos²θ: 1.5 % at 7°, 5 % at 13°, 38 % at 38°.
- **Itzamna**: the fixture records 38.1° of tilt at burnout; Bowshock's flight has 13.0° there. That one difference is of the size of the whole +23 % error.
  The flight is also flown on the team's 9,056 N·s curve, 6.4 % below the certified M2500T (9,671 N·s), so its motor is not what makes it high.
- **Adventurer, 17 Apr 2021** (J530, +17.5 %): boost +2.8, coast +11.0; the course page says "Both of the 17 Apr 2021 flights weathercocked a fair amount";
  the fixture flies a vertical rod in 4 mph.
- **Adventurer, 11 Jun 2022** (J530-b, +8.2 %): 1,106 m downrange at apogee (fixture note); coast part +3.1 % where the straight flights have +0.4 and +2.1.
- **Hyperion**: logged tilt 8.6° at burnout against Bowshock's 7.6°, rising to 20° by 12 s against 11°: about 1–2 % of apogee `[INFERENCE: cos² of the difference]`.
- Rail exit speed and rail friction: not measurable from these logs (the barometers lag in the first seconds). No direct evidence either way; the weighed
  airframe's I/m of 0.98–0.99 over the whole burn leaves no room for a loss above 1–2 % of impulse.

**Verdict.** Explains three individual flights (about 3–7, 11 and 20 points); it is a property of those flights, not a model bias. The scorecard cannot fly a
tilt history it is not given.

### 4.4 Barometric altimeter bias

- **Temperature conversion.** The `.ork` fixtures' site temperature is a sun-heated bay sensor. With it, Hyperion's barometric apogee converts to 3,076 m
  geometric against 2,940 m (GPS) and 2,912 m (inertial); Prometheus' to 4,304 m against 4,132 m (GPS) and 4,121 m (inertial). The conversion is 4–5 % too
  large, so the scorecard's errors on these two flights are **too small**: against the GPS, Bowshock is +22.3 % on Hyperion (scored +17.2 %) and +9.2 % on
  Prometheus (scored +5.3 %).
- **Lag and position error**: large during the boost (section 2), gone by apogee. Peak height loss for a lag τ is gτ²/2: centimetres.
- Two altimeters on one rocket agree to a median 0.37 % (59 flights; apogee-bias.md §3).

**Verdict.** Not a cause of the over-prediction. Two corrections follow: use an air temperature (reanalysis, as the HMC 2022 fixtures do) instead of a bay
temperature for the three hot `.ork` flights, which will raise their errors; and stop scoring the UND barometer-derivative "peak speeds".

### 4.5 Excrescence drag during the boost only

Drag impulse during the burn, as a share of the motor's impulse (Bowshock): Hyperion 4.7 %, UND 1–7 %, Adventurer 4–12 %, Prometheus 11.6 %, E190 6–17 %
(J150 27.5 %), Wildhorn 26.9 %. To produce the measured I/m shortfalls by drag alone, the boost drag would have to be 4.7 × Bowshock's on Hyperion and
2.1–2.5 × on Prometheus. On the weighed airframe the boost I/m is 0.98–0.99 and the coast CdA/m 1.01–1.02: no sign of drag that exists only under thrust
beyond about 1 % of impulse. The excrescence allowances of the aircraft literature (Hoerner, *Fluid-Dynamic Drag*, ch. V; DATCOM; not re-read for this note) act in
the coast as well; the coast is where they would show, and it shows +0.4 to +2.1 % of apogee on the straight Adventurer flights.

**Verdict.** Not supported by the logs. The exception that cannot be ruled out is supersonic power-on drag on the E190 (section 4.2).

### 4.6 The finish default

With the fixture mass, measured coast CdA/m over Bowshock's at the 20 µm headline finish is 1.01–1.02 on the straight Adventurer flights, 1.10 on Hyperion,
0.83 on Prometheus (0.95 at its sourced mass) and 1.09–1.18 on the E190 (offset-closed, ±5 % or worse). A 60 µm default raises friction about 25 % and
took the scratch bias of `supersonic-flight-diagnosis.md` §10.3 from +6.5 % to −0.7 %; it would do so by adding coast drag the weighed airframe does not have,
to cancel a boost error. Measured hobby finishes convert to about 0.1–14 µm (apogee-bias.md §2).

**Verdict.** The 20 µm default is not contradicted by the one airframe with known mass (its coast drag is 1.00, 1.00, 0.95, 0.89 of the model's after the second reduction, `docs/research/base-drag.md`); it is not tested by the `.ork` flights, whose finishes differ (Itzamna's file says 150-500 µm).

### 4.7 Thrust-curve shape and ignition delay

Time of peak speed, measured / Bowshock: Adventurer 1.95/1.95, 1.84/1.95, 1.11/1.06, 2.06/1.84 (J570W), Hyperion 2.88/2.94, Prometheus 4.76/4.61. Time to
apogee over the 11 fixtures that log it: mean error +0.1 %, mean |error| 2.0 % (`docs/validation.md`). The J570W's measured burn is 0.2 s longer than the
file's, one more sign that the file is not the motor that flew. Ignition delay does not enter: every comparison is from first motion, and the apogee of a
vertical flight does not depend on when the motor lit.

**Verdict.** Not a cause.

## 5. Proposals

### 5.1 Made: fly the certified impulse

`Motor::certified_scale()` (`crates/bowshock-motors/src/motor.rs`) = `listed_impulse / total_impulse()`. `from_model::thrust_curve` and the scorecard's own
curve builder multiply the file's thrust by it, so the flight flies the file's shape at the certified total impulse. It is 1 for a motor read from a user's
file (no listing) and for a file more than 15 % off its listing (`CERTIFIED_SCALE_LIMIT`: beyond twice NFPA's 6.7 % the two describe different things, e.g.
RATT K600, 614 N·s in the file of a 2,170 N·s motor; those stay as they are and stay on the AUDIT list).

- Reason: the listing is the certifier's measured mean; a data file is one trace and, as the J570W shows, sometimes of a superseded motor. This is a data
  rule, with no number taken from a flight.
- Fixtures it moves: J570W ×0.941 (4 flights), K550W ×0.947 (ion-drive), J510W ×0.984, N5800 ×0.989, J825R and I284W ×1.013, the rest within ±0.8 %.
- It makes one flight worse on purpose: ion-drive −9.8 % → −14.8 % (the K550W file is 5.6 % above its certification; the flight was already low).

### 5.2 Made: Prometheus at its sourced mass

A new optional fixture key `flown.dry_mass_kg` (documented in `ork/README.md`) is flown by the headline of an `.ork` fixture; the design-setting column keeps
the `.ork`'s own mass. Set for `wert-prometheus-2022` only: 13.93 kg with the source quoted in the fixture. Effect: apogee +5.3 % → −0.3 %, peak speed
+16.6 % → +6.1 %.

### Effect of 5.1 + 5.2 (`docs/validation.md`, `baseline.json` regenerated)

| | apogee, holdout (22) | apogee, training (20) | peak speed, holdout (8) | peak speed, training (7) |
|---|---|---|---|---|
| HEAD | 10.5 % / +8.5 % | 7.1 % / +5.8 % | 9.1 % / +4.9 % | 4.6 % / +3.1 % |
| after | **10.2 % / +8.1 %** | **6.4 % / +4.5 %** | **8.1 % / +3.8 %** | **3.8 % / +2.3 %** |

(mean |error| / bias.) Flights that move by more than a point: byrum +4.1 → −2.3, hmc-adventurer-2022-j570w +8.8 → +2.3, hmc-e190-j570w +20.0 → +13.5,
raven +19.2 → +13.6, ion-drive −9.8 → −14.8, dont-debate-this +7.1 → +4.7, wert-prometheus-2022 +5.3 → −0.3, hmc-adventurer-j510w +3.8 → +2.4,
hmc-e190-j510w +2.9 → +1.3, hyperion-ii +17.2 → +18.2, gibb +7.3 → +9.1, thunder-and-lightning +11.4 → +13.2, und-2024-scale +9.0 → +10.8,
hmc-adventurer-2022-j825r +4.5 → +5.9, hmc-e190-j825r +6.1 → +7.4 (the last six use files 0.7–1.3 % *below* their listing).

At the time of writing `cargo test --release -p bowshock-sim -p bowshock-motors` passed (two `pods.rs` assertions that compared the flown curve with the raw file were updated; the regression baseline was rewritten by `scorecard --write-baseline`). Open at that time, to be checked against `docs/aero-changelog.md` entry 19: the motor picker's impulse figures, `crates/bowshock-analyze/src/analyze/cfd/tests/flights.rs` (builds its own curve from the file), and `tests/data/validation/level3.json`.

### 5.3 Not made: a global delivered-impulse factor

Done as the rule asks, on the corrected model (a scratch script, not kept; the factor multiplies every thrust curve; grid 0.92–1.00 in steps of 0.0025; airframes:
byrum, cancer-descending, dont-debate-this, ion-drive, rabia, torrent, wildhorn, HMC Adventurer (6 flights), HMC E190 (7 flights)).

| fit | factor | training mean \|e\| / bias | leave-one-airframe-out, flights | leave-one-airframe-out, airframes weighted equally | airframes improved |
|---|---|---|---|---|---|
| none | 1.000 | 6.42 % / +4.46 % | 6.42 % / +4.46 % | 5.53 % | – |
| flights weighted equally | 0.975 | 5.44 % / +1.78 % | 5.69 % / +2.04 % | 6.05 % | 4 of 9 |
| airframes weighted equally | 0.995 | 6.11 % / +3.92 % | 6.55 % / +3.69 % | 6.27 % | 4 of 9 |

The factor helps the two HMC airframes, Don't Debate This and Torrent, and hurts byrum (2.3 → 4.9), cancer-descending (0.6 → 3.8), ion-drive (14.8 → 17.1),
rabia (0.4 → 3.4) and wildhorn (2.1 → 4.3). **It fails leave-one-airframe-out** at the airframe level and is rejected, the same outcome as the aerodynamic
calibration ("no factor passed"). The holdout was then evaluated **once**, at 0.975: apogee 10.24 % / +8.09 % → 8.28 % / +4.51 %; peak speed 8.07 % / +3.77 %
→ 7.74 % / +1.06 %. The holdout gain comes from the flights of section 4.2–4.3 whose error is mass and trajectory; a thrust factor would be standing in for
them. The holdout must not be used again for this factor.

### 5.4 Monte Carlo thrust dispersion

- **The 3 % standard deviation is right**: 1.9 % measured here (6 flights, one airframe), 2.5–3.1 % for one certification test from the TMT repeat tests,
  0.6 % median firing-to-firing, 6.7 % the certification limit. No change.
- **A mean of about −2 %** (centre the thrust draw on 0.98) is supported by the weighed airframe (0.978 ± 0.008), the TMT repeat tests (−2.7 %) and the
  training fit (0.975), but each is thin and the factor fails leave-one-airframe-out as a correction of the nominal flight. `[INFERENCE]` If you want the
  predicted interval to say what the evidence says, shift only the Monte Carlo's centre and say so beside the result; do not move the nominal apogee. Not
  implemented; it needs your call, and the `--level3` coverage (0.33 / 0.56 inside the 68 / 90 % interval with thrust + mass) would have to be re-run to show
  what it does.
- **Dry mass 2 % is too narrow for a design that has not been weighed**: the published as-built spread is +7.4 % median with an interquartile range of
  −1.4 to +13.1 %. The app cannot know whether a mass is weighed; a sentence beside the result ("weigh the finished rocket: unweighed designs fly a median 7 %
  heavier") costs nothing and addresses the largest cause found here.

### 5.5 Fixture corrections from sources, not made

| fixture | what | why | expected effect |
|---|---|---|---|
| hyperion-ii, wert-prometheus-2022, itzamna-lonestar-2026 | `site.temperature_f` from reanalysis (as the HMC 2022 fixtures) instead of the bay sensor | section 4.4: the bay value over-converts by 4–5 % against GPS and inertial height | errors rise by about 4 points on the first two; honest, not better |
| und-2023-03-05, und-2023-04-02, und-2024-fullscale, und-2024-scale | drop `peak_velocity_fps` from the scored values | barometer derivative taken while the barometer lags; the peak is 0.6 s after burnout | holdout peak-speed set 8 → 4 flights |
| itzamna-lonestar-2026 | mark as not reproducing the flown trajectory (38° at burnout) | section 4.3 | none on the number; explains it |
| hmc-adventurer-j530, hmc-adventurer-2022-j530-b | quote the source's "weathercocked a fair amount" / the 1.1 km arc in `confidence_reason`, confidence `low` | section 4.3 | none on the number |
| hmc-e190-* | the Raven accelerometer note is right; the AIM XTRA files of the same page are a second accelerometer and GPS for six of the seven flights | section 2 | – |

## 6. What remains, and the data that would settle it

| open | what the evidence allows | what would settle it |
|---|---|---|
| Hyperion +17 % (+22 % against GPS) | 21 % more mass, or air brakes out, or both; coast drag then 1.1–1.3 × Bowshock's | the team's weighed launch mass and the air-brake log (werocketry) |
| UND flights +3 to +27 % | mass, wind (17 mph on the 2024 full-scale), revision | the flight readiness reports' as-flown mass tables |
| E190 boost 8–16 % slow on five motors | 0.15–0.3 kg unrecorded mass, or supersonic power-on drag low, within ±5 % instrument doubt | one weighing of the stored rocket, or the course's launch mass sheet (R. E. Spjut, HMC) |
| hmc-e190-j150 +19 % | boost part +21 %; a 6.4 s burn at Mach 1; also +17 % in the course's own OpenRocket run | the same, plus a static test of the J150 |
| delivered impulse −2 % | 0 to −4 % | 2–3 current reloads of one common motor on a stand calibrated across its range with dead weights |
| the residual +2 to +6 % on the weighed airframe | impulse −2 %, coast drag 1–2 % low | more flights of a weighed rocket with a closing accelerometer: the HMC 2023–24 Vulcanite and Weasel logs on the same page (mass stated "with avionics") are the nearest candidates |
| Proteus 6, Qu8k +25, +30 % | coast drag above Mach 2 (existing open item) | unchanged |

## 7. Reproduce

What the repository reproduces: the scorecard before and after the two corrections (section 5: `BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard`, compared with `-- --compare` against the `target/scorecard.json` of commit `5384615`), the coast logs (`tools/flight-comparison/coast-logs/`, `fetch-logs.sh`) and the per-flight comparison tables (`tools/flight-comparison/run.sh`).
What it does not: the boost/coast split, `I/m` and the leave-one-airframe-out factor fit of sections 2-5.3 (scratch scripts over the course logs, the HMC Raven, Teensy and AIM XTRA files of <https://pages.hmc.edu/spjut/AdvRoc/FlightData.md.html> and the EPFL AltiMAX sheet); they stand as the author's recorded results.
