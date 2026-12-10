# Descent validation: rates, time, and why the drogue is too fast

2026-12-10. Method and scorecard section: `crates/bowshock-sim/tests/scorecard/descent.rs`, `docs/validation.md` "Descent rate and descent time". Data: `measured.descent` of 13 flight fixtures (README of `crates/bowshock/assets/validation/flights/`), extracted by `tools/flight-comparison/coast-logs/descent.py`.

## Summary

* **Descent is not accurate.** Over the 10 flights where the log and the canopies allow a score (13 carry a logged descent): drogue rate mean |e| 47.9 %, bias +43.8 % (n 9, model too fast); main rate 23.9 % / +5.8 % (n 10, signs differ by flight); descent time 28.6 % / -14.5 % (n 10). Training and holdout disagree in sign, which is what an input problem looks like (below).
* **One systematic error with a published explanation: the drogue.** On the six training flights the model's drogue descent is 34-82 % too fast (five Harvey Mudd Adventurer flights with a weighed mass and a stated 12 in drogue: +54 to +82 %; Wildhorn +34 %), and the descent time 27-37 % too short. The model counts only an airframe's end-on area (`HANGING_CD` = 0.5, "an own estimate") under any canopy; a rocket hangs under a small drogue broadside. Adding the airframe's broadside drag area with the constants the model already holds for a tumbling body (`0.56 A_profile + 1.42 A_fin`, OpenRocket's measured drop-test values, Niskanen 2013) takes the six training drogue rates to mean |e| 5.0 % (bias +1.8 %) and the six descent times to 3.9 % (bias -0.5 %). **No constant was fitted**, but the idea was tried after seeing these errors, so it is not a test; on the three holdout flights it is worse (see below), and those three have design-file masses (apogee already +23 to +25 % high on two of them, which is what a mass too low does).
* **Main rate: no systematic sign.** HMC Adventurer (weighed mass, Cd 0.75 stated) +9 to +22 % (one +60 %); the design-file flights -28 to -32 % (three) and +6.5 % (one); Wildhorn +17 %. The model's physics is `D = 1/2 rho v^2 Cd A` and the checks below find nothing wrong with it; the scatter is the canopy as flown and the mass as flown, which no fixture records.
* **Landing distance and drift are not scored**: the logs give the landing point (GPS, 9 flights) but no wind aloft, rail azimuth or ascent weathercocking. Measured landing points are listed for reference.
* **Apogee numbers are identical** before and after (scorecard JSON of the HEAD build against this one: all 42 flight rows bit-identical in every key except the added `descent`; `no_headline_is_worse_than_the_baseline` passes).

## What was extracted

1 script, one extraction rule for every log (header of `descent.py`). Altitude series per altimeter, feet above the pad: apogee = maximum of a running median; landing = first time from which the altitude stays within 15 ft of its settled level for 20 s; **descent time = landing - apogee**; **main deployment** = the instrument's event where the log has one (Altus state; Prometheus 1,504 ft, Hyperion 1,410 ft), else the onset of the drop of the descent rate; **steady rates** = least-squares slope of altitude against time over an altitude window (heights above the landing level), stored in the fixture and applied identically to the model's trajectory (read as the altimeter reads it for a barometric log, as the apogee is).

| flight | log | datum | descent time s | drogue ft/s | main ft/s | main opened ft (logged / design) | landing from pad ft, bearing |
|---|---|---|---|---|---|---|---|
| und-2023-03-05 | two StratoLoggers, 20 Hz (UND-ARC/RocketModels-2023 @922c084) | baro | 117.9 | 68.0 | 23.8 | 480 / 700 | none (no GPS) |
| und-2023-04-02 | two StratoLoggers | baro | 296.1 | 66.0 (10 s only, unscored) | 17.6 | 4,932 / 700 | none |
| und-2024-fullscale | two StratoLoggers (Nasa-SLI-2024 @97bee76) | baro | 59.8 | 105.0 | 28.7 | 644 / 600 | none |
| und-2024-scale | one StratoLogger | baro | 22.4 | none (3 s) | 29.5 | 514 / 600 | none |
| wert-prometheus-2022 | TeleMetrum + TeleMega, 100 Hz (RocketPy @d703905) | baro, Altus main event | 194.5 | 87.5 | 21.1 | 1,504 / 1,500 | 3,854 ft, 341 deg |
| hyperion-ii | TeleMega (werocketry/Hyperion-II @efda132) | baro, Altus main event | 32.5 | none (ballistic) | none | 1,410 / 1,500 | 5,233 ft, 272 deg |
| itzamna-lonestar-2026 | SRAD pressure log 47 Hz + GPS (Lmx154 @80c9cd6) | baro | 132.1 | 92.3 | 23.5 | 733 / 1,300 | 8,718 ft, 102 deg |
| hmc-adventurer-2022-j530-a / -j570w / -j530-b, 2021 j510w / j530 | on-board Featherweight GPS (HMC course page) | GPS | 190.9 / 172.3 / 196.4 / 210.7 / 187.8 | 61.0 / 64.6 / 56.6 / 55.5 / 61.3 | 20.0 / 22.1 / 20.0 / 21.6 / 15.0 | 668 / 733 / 729 / 783 / 802 vs 656 | 1,618 / 2,112 / 8,953 / 475 / 3,455 ft |
| wildhorn-euroc22 | SRAD telemetry GPS, one packet per 7-10 s (EPFL, GPL data, numbers only) | GPS | 417.6 (+-8) | 84.3 | 22.7 | 1,335 / 1,312 | 9,841 ft, 173 deg |

The UND files' second altimeter agrees with the first to 0.2 ft/s and 0.1 s. The fixtures carry every figure with its uncertainty and the log columns.

## Results

Model = the headline build as shipped, flown to the ground with the fixture's own canopies (an `.ork` design's devices, or the fixture's two canopies for the HMC and Wildhorn fixtures), the main opened at the altitude where the log's rate starts to fall. Error = model / measured - 1.

| flight | split | device | canopy (Ø, Cd, Cd basis) | main opened at, ft: logged / flown / design | measured ft/s | Bowshock ft/s | error | diagnostic: + airframe broadside drag on the drogue | status |
|---|---|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | training | drogue | 0.30 m, 0.75 (stated) | apogee | 61.0 ± 0.6 | 102.0 | +67.2 % | 61.6 (+0.9 %) | scored |
| hmc-adventurer-2022-j530-a | training | main | 1.14 m, 0.75 (stated) | 668 / 668 / 656 | 20.0 ± 0.8 | 24.4 | +22.2 % | - | scored |
| hmc-adventurer-2022-j530-b | training | drogue | 0.30 m, 0.75 (stated) | apogee | 56.6 ± 0.5 | 101.3 | +78.9 % | 61.1 (+8.0 %) | scored |
| hmc-adventurer-2022-j530-b | training | main | 1.14 m, 0.75 (stated) | 729 / 729 / 656 | 20.0 ± 0.7 | 24.3 | +21.7 % | - | scored |
| hmc-adventurer-2022-j570w | training | drogue | 0.30 m, 0.75 (stated) | apogee | 64.6 ± 0.6 | 99.4 | +53.9 % | 60.0 (-7.1 %) | scored |
| hmc-adventurer-2022-j570w | training | main | 1.14 m, 0.75 (stated) | 733 / 733 / 656 | 22.1 ± 0.5 | 24.0 | +8.7 % | - | scored |
| hmc-adventurer-j510w | training | drogue | 0.30 m, 0.75 (stated) | apogee | 55.5 ± 0.5 | 101.2 | +82.4 % | 61.1 (+10.1 %) | scored |
| hmc-adventurer-j510w | training | main | 1.14 m, 0.75 (stated) | 783 / 783 / 656 | 21.6 ± 0.5 | 24.2 | +12.2 % | - | scored |
| hmc-adventurer-j530 | training | drogue | 0.30 m, 0.75 (stated) | apogee | 61.3 ± 0.6 | 99.0 | +61.4 % | 59.7 (-2.6 %) | scored |
| hmc-adventurer-j530 | training | main | 1.14 m, 0.75 (stated) | 802 / 802 / 656 | 15.0 ± 0.6 | 23.9 | +59.6 % | - | scored |
| wildhorn-euroc22 | training | drogue | 0.75 m, 0.80 (auto) | apogee | 84.3 ± 1.8 | 112.7 | +33.7 % | 85.3 (+1.2 %) | scored |
| wildhorn-euroc22 | training | main | 2.00 m, 1.20 (stated) | 1335 / 1335 / 1312 | 22.7 ± 1.1 | 26.7 | +17.4 % | - | scored |
| hyperion-ii | holdout | drogue | 0.61 m, 1.60 (stated) | apogee | - | - | - | - | unscored |
| hyperion-ii | holdout | main | 2.44 m, 2.20 (stated) | 1410 / - / 1500 | - | - | - | - | unscored |
| itzamna-lonestar-2026 | holdout | drogue | 0.61 m, 2.20 (stated) | apogee | 92.3 ± 3.0 | 79.0 | -14.4 % | 62.5 (-32.3 %) | scored |
| itzamna-lonestar-2026 | holdout | main | 2.74 m, 2.20 (stated) | 733 / 733 / 1300 | 23.5 ± 0.7 | 16.4 | -30.3 % | - | scored |
| und-2023-03-05 | holdout | drogue | 0.71 m, 0.80 (stated) | apogee | 68.0 ± 1.9 | 91.8 | +35.0 % | 61.2 (-10.0 %) | scored |
| und-2023-03-05 | holdout | main | 3.66 m, 0.80 (stated) | 480 / 480 / 700 | 23.8 ± 0.8 | 17.2 | -27.8 % | - | scored |
| und-2023-04-02 | holdout | drogue | 0.71 m, 0.80 (auto) | apogee | 66.0 ± 4.3 | 99.5 | - | 67.9 | unscored |
| und-2023-04-02 | holdout | main | 3.66 m, 0.80 (auto) | 4932 / 4932 / 700 | 17.6 ± 0.5 | 18.7 | +6.5 % | - | scored |
| und-2024-fullscale | holdout | drogue | 0.71 m, 0.80 (auto) | apogee | 105.0 ± 2.5 | 100.7 | -4.1 % | 65.5 (-37.7 %) | scored |
| und-2024-fullscale | holdout | main | 3.66 m, 0.80 (auto) | 644 / 644 / 600 | 28.7 ± 2.4 | 19.4 | -32.3 % | - | scored |
| und-2024-scale | holdout | drogue | 0.46 m, 0.74 (stated) | apogee | - | - | - | - | unscored |
| und-2024-scale | holdout | main | 1.68 m, 0.20 (stated) | 514 / 514 / 600 | 29.5 ± 1.0 | 29.8 | - | - | unscored |
| wert-prometheus-2022 | holdout | drogue | 0.46 m, 1.60 (stated) | apogee | 87.5 ± 1.7 | 117.0 | - | 82.1 | unscored |
| wert-prometheus-2022 | holdout | main | 1.52 m, 2.20 (stated) | 1504 / - / 1500 | 21.1 ± 0.5 | 26.9 | - | - | unscored |

| flight | split | measured s | Bowshock s | error | diagnostic: + broadside drag | status |
|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | training | 190.9 ± 1.5 | 127.7 | -33.1 % | 193.8 (+1.5 %) | scored |
| hmc-adventurer-2022-j530-b | training | 196.4 ± 1.5 | 129.6 | -34.0 % | 195.4 (-0.5 %) | scored |
| hmc-adventurer-2022-j570w | training | 172.3 ± 1.5 | 119.4 | -30.7 % | 178.3 (+3.5 %) | scored |
| hmc-adventurer-j510w | training | 210.7 ± 1.5 | 132.4 | -37.2 % | 198.7 (-5.7 %) | scored |
| hmc-adventurer-j530 | training | 187.8 ± 1.5 | 132.0 | -29.7 % | 197.4 (+5.1 %) | scored |
| wildhorn-euroc22 | training | 417.6 ± 8.0 | 306.5 | -26.6 % | 389.2 (-6.8 %) | scored |
| hyperion-ii | holdout | 32.5 ± 1.5 | 193.6 | - | - | unscored |
| itzamna-lonestar-2026 | holdout | 132.1 ± 1.5 | 179.3 | +35.7 % | 216.2 (+63.7 %) | scored |
| und-2023-03-05 | holdout | 117.9 ± 1.5 | 100.6 | -14.7 % | 137.9 (+17.0 %) | scored |
| und-2023-04-02 | holdout | 296.1 ± 1.5 | 268.7 | -9.3 % | 280.8 (-5.2 %) | scored |
| und-2024-fullscale | holdout | 59.8 ± 1.5 | 80.7 | +34.9 % | 106.8 (+78.7 %) | scored |
| und-2024-scale | holdout | 22.4 ± 1.5 | 23.2 | - | - | unscored |
| wert-prometheus-2022 | holdout | 194.5 ± 1.5 | 151.9 | - | - | unscored |

| quantity | split | n | mean \|e\| % | bias % | worst \|e\| % |
|---|---|---|---|---|---|
| drogue rate | training | 6 | 62.9 | +62.9 | 82.4 |
| drogue rate | holdout | 3 | 17.9 | +5.5 | 35.0 |
| drogue rate | **all** | 9 | 47.9 | +43.8 | 82.4 |
| main rate | training | 6 | 23.6 | +23.6 | 59.6 |
| main rate | holdout | 4 | 24.2 | -21.0 | 32.3 |
| main rate | **all** | 10 | 23.9 | +5.8 | 59.6 |
| descent time | training | 6 | 31.9 | -31.9 | 37.2 |
| descent time | holdout | 4 | 23.6 | +11.7 | 35.7 |
| descent time | **all** | 10 | 28.6 | -14.5 | 37.2 |
| drogue rate, diagnostic (broadside drag added) | training | 6 | 5.0 | +1.8 | 10.1 |
| drogue rate, diagnostic (broadside drag added) | holdout | 3 | 26.7 | -26.7 | 37.7 |
| drogue rate, diagnostic (broadside drag added) | **all** | 9 | 12.2 | -7.7 | 37.7 |
| descent time, diagnostic | training | 6 | 3.9 | -0.5 | 6.8 |
| descent time, diagnostic | holdout | 4 | 41.1 | +38.5 | 78.7 |
| descent time, diagnostic | **all** | 10 | 18.8 | +15.1 | 78.7 |

## What is unscored, and why

* **hyperion-ii**: the recovery failed. TeleMega vertical speed grows at about 8 m/s^2 for 20 s after the drogue state to 174 m/s (Blue Raven: 600 ft/s at 1,594 ft); the main fired at 174 m/s and the rocket still hit the ground at about 40 m/s. No steady canopy descent exists; the model, flown with the design's canopies, takes 194 s to land against 32.5 s. (Interesting for range safety: the landing was 5,233 ft from the pad at about 40 m/s.)
* **wert-prometheus-2022**: two transcriptions of the team's canopies disagree on the size (the `.ork` RocketSerializer conversion has 60 in main and 18 in drogue; RocketPy's notebook for the same flight has 72 in and 24 in with the same Cd 2.2 / 1.6). The size flown is not known, so no score. For information: the log implies a main drag area 1.6 times the `.ork`'s (model 26.9 against 21.1 ft/s) and the RocketPy main is 1.44 times it; and with the broadside diagnostic the model's descent time is 195.2 s against 194.5 s measured.
* **und-2024-scale**: Cds of 0.195 (main) and 0.743 (drogue) in a file named `post_analysis`: not canopy drag coefficients, probably fitted to this flight [INFERENCE]; not an independent test.
* **und-2023-04-02 drogue**: the main opened at 4,900 ft instead of 700 ft, leaving 10 s of drogue descent; no steady phase.
* A canopy whose diameter or Cd is missing from a fixture is unscored and never flown on a default (`a_canopy_without_a_stated_size_is_unscored`): none of the 13 fixtures has one today.
* Cd `auto` (UND 2023-04-02, 2024 full-scale, Wildhorn drogue) is OpenRocket's default 0.8, not a value for the canopy: scored, labelled `auto`.

## Diagnosis

**What I checked and ruled out**

* **Density aloft.** Descent speed should go as rho^(-1/2). Over Wildhorn's 6,000-22,600 ft drogue descent (density ratio 1.68, GPS altitude, site 25 C) the logged rate gives an exponent of -0.54 (physics -0.50); the narrower Prometheus and Itzamna ranges (ratio 1.2) are noisy (-0.87, -0.66). The model's atmosphere is ISA with the site's temperature offset and the log's own pressure altitude is converted the way an altimeter reads it, so a density error would have to be 30-80 % to explain the drogue error: it is not.
* **Inflation.** The log's rate takes 1.2-3.1 s from the onset to within 20 % of its steady main value (UND 1.2, 1.8, 3.1 s; HMC J570W 2.0 s); the model inflates over 0.2-1.5 s (Knacke's fill-distance rule, `t = 8 D / v`). The unmodelled seconds are 1-3 % of any scored descent time. It is not the cause of the 27-37 % time error.
* **Line drag.** Not modelled separately: a canopy's published Cd0 is measured with its lines on, and the line length changes it only by single-digit percent (a third-party reading of Knacke's Figure 5-20: lines of 0.75 D0 cost 7-9 % of Cd0 against longer ones, and the files' 0.3 m lines on a 1.14 m canopy are about 0.26 D0), which would make the real canopy *less* draggy, the wrong sign for the main (+9 to +22 % fast) and far too small for the drogue.
* **Deployment altitude.** Flying the design's altitudes instead of the logged ones changes no steady rate and moves a descent time by 0.2-20 points (Itzamna +36 % becomes +56 %, UND 2023-03-05 -15 % becomes -6 %); for UND 2023-04-02, where the main opened 4,200 ft above the design's altitude, the design altitude does not describe the flight at all (time -68 %).
* **The instrument.** Barometric altitude is converted the way the altimeter reads it (`indicated_above_pad`); the GPS flights are geometric. The conversion changes a rate by 0-7 % (the hot-day flights most).
* **Importer defaults.** A parachute's drag area is `Cd * pi d^2 / 4` of the file's numbers; the importer's 0.3 m diameter and 0.8 Cd defaults are not used by the descent scorecard (a missing number makes the device unscored).

**The drogue (systematic).** Training flights: Adventurer (2.04 kg weighed, 1.7 m by 57.5 mm airframe, 12 in drogue, Cd 0.75): model 99-102 ft/s against 55.5-64.6 ft/s measured. The total drag area the log needs, `2 m g / (rho v^2)` with the model's 2.4 kg at landing and a density of about 0.93 kg/m^3 at 8,000 ft on a 94 F day, is about 0.15 m^2; the drogue alone is 0.055 m^2; the 0.09 m^2 left is what the model's tumble constants give for this 1.69 m by 57.5 mm airframe (0.095 m^2; a cylinder of that size lying across the flow at Cd 1.2 would be 0.117 m^2). UND 2023-03-05 (apogee +1.3 %, so the design mass is not far off) needs about 0.60 m^2 (14.4 kg at 1.1 kg/m^3) against its drogue's 0.318: 0.28 m^2 more, where the tumble constants give 0.42 m^2 (the diagnostic then lands 10 % slow). A design with a recovery plan hangs a tethered airframe end-on (0.5 on its cross-section: 0.01 m^2 per section) and a fixture without one fades the airframe's drag out as a canopy fills: right under a main canopy at 5-9 m/s, wrong under a drogue.

**The main (not systematic).** Four weighed-mass, stated-Cd Adventurer flights are 9-22 % fast (the fifth, a hot afternoon, is 60 % fast: a 15 ft/s descent where the other four are 20-22, an updraft is the likeliest cause [INFERENCE]); Knacke (NWC TP 6575, p. 5-17) states that unstable solid canopies "increase their drag coefficient with decreasing rates of descent because of the change in descent behavior from oscillation to glide", and a third-party compilation of his Figures 5-18 and 5-24 (below) reads 0.85-1.05 for solid flat canopies at 15-20 ft/s against the 0.75-0.78 the importer's default and the design files use: a 5-14 % slower descent, the HMC sign. The three design-file flights where the model is 28-32 % slow (Itzamna, UND 2023-03-05, UND 2024 full-scale) need about half the design file's drag area (`(model/log)^2` = 0.49, 0.52, 0.46) while UND 2023-04-02 on the same 12 ft canopy needs 1.13: the same canopy cannot be both, so these four are dominated by what is not in the fixtures (the mass flown, the canopy flown): UND 2024 and Itzamna are the two flights whose apogee the model over-predicts by 25 % and 23 % with the design-file mass. Itzamna's Cd 2.2 is a maker's figure on a different area basis (Fruity Chutes states 2.2 on the projected area, net of the spill hole, per the compilation below), so `Cd pi d^2/4` with the nominal diameter over-states its drag area.

## Proposed fix (published data only), not applied

1. **Drogue: add the airframe's broadside drag area to a drogue-phase body.** Replace the hanging-in-line drag of a body under only a drogue-class device (one that deploys at apogee or ejection, before any main) with `Cd A = 0.56 A_profile + 1.42 A_fin` (Niskanen 2013; `TUMBLE_CD_BODY` and `TUMBLE_CD_FIN` are already in `bowshock-model/src/recovery.rs`), and keep the end-on 0.5 once a main canopy is open. In the scorecard's diagnostic this is a one-line change to the drogue's `Cd A` (`descent.rs::tumble_cda`). Results above: training drogue 5.0 % / +1.8 %, time 3.9 % / -0.5 %.
   * **Status: unproven.** The three holdout flights with a score get worse (drogue -10 %, -32 %, -38 %; time +17 %, +64 %, +79 %). Two of them are the apogee over-predictions of +23 % and +25 % (a mass too low makes the model fall too slowly), and the third's main rate is also off by 28 %; the descent times are dominated by the main phase there. Prometheus (unscored) gets a descent time of 195.2 s against 194.5 s. A fresh holdout with a weighed mass (the HMC page has more flights: the E190 airframe has a weighed mass but no recovery data was found; J825R 2022 is in a ground log shared with two other rockets) is what would decide it. The rule for the two bodies (one below a drogue, many below a main) also needs a flight with a payload section hanging apart.
2. **Main canopy Cd: no change from this data; make it uncertain.** Treat Cd as 0.75-1.05 (Knacke's range at hobby descent speeds) with the speed dependence rather than 0.8 or `auto`; Firth's 15 flights of one canopy span -15 % to +19 % in descent speed (Peak of Flight 662) and the importer should record the area basis of a stated Cd. The scorecard shows the effect of a Cd error directly: the main error is `sqrt(Cd_file / Cd_flown) - 1`.
3. **Importer / UI: warn on `auto` and on Cd > 1.3 on a nominal diameter** (maker's figures on projected area), and show the descent rate with its uncertainty band in the app. No number should be presented to a range safety officer to better than the 25 % the mean main error here gives.

Sources read for this note (accessed 2026-12-10): Knacke, *Parachute Recovery Systems Design Manual*, NWC TP 6575 (1991), archive.org DTIC ADA247666, p. 5-17 (the statement quoted above, read in the OCR text); Niskanen, *Development of an Open Source model rocket simulation software* (2009) and the OpenRocket technical documentation section 3.5 for the tumble constants (already cited in the model); the compilation `docs/research/hobby-parachute-cd.md` of github.com/nrdptel/fusionspace-eridanus (third party, a secondary source: Knacke's Table 5-1 values, Figures 5-18/5-24/5-20 readings, Fruity Chutes' area basis, Firth's 15-flight series; I did not check its figures against Knacke's plots).

## Choices made, and what I looked at

* **Split.** A flight's descent is on its flight's side (`flights.toml`; the seven `.ork` flights holdout; Adventurer, Wildhorn training). The data were extracted before the model was run on them. The extraction rules changed after the first model run in two ways that cannot change an apogee or a UND/Itzamna value (checked: those fixtures' numbers are identical before and after): the straight-line extrapolation of the logged-event altitude (Altus flights only, both unscored), and sample-rate handling for the 1 Hz GPS logs (HMC and Wildhorn, written before the model was run on them).
* **What I looked at.** All of it: I read every holdout descent result while diagnosing, and the broadside idea was tried after seeing the training errors and then evaluated on the holdout. Anything built on it needs a holdout I have not seen. The model was not changed.
* **Model inputs taken from the log**: the altitude where the main starts to slow the rocket (a setting of the altimeter). **Model inputs not in the design files, chosen by me**: every joint of an `.ork` design's recovery plan flown tethered (`joints_tethered`): the 2024 design files carry no shock cord and the model otherwise drops the sections of the rocket into separate bodies, leaving the altimeter bay's mass under a drogue and the log nowhere to match (seen on the first run: UND 2024 main +107 %); all logged flights were recovered in one piece [INFERENCE for UND 2024; the Adventurer and Wildhorn fixtures have no descent plan].
* **Canopy basis.** Design-file Cd and diameter as stated; `auto` flagged. Not scored on a guess; the conservative option throughout (unscored rather than scored when two sources disagree or the recovery failed).
* **Not covered**: the six HMC E190 flights (the course page has no recovery data for that airframe), the 9 Jun 2022 Adventurer J825R flight (ground log shared with two other rockets), the RASAero II example flights (no descent logs; the `.CDX1` files carry no canopy data), the Rocket Flight Database (apogees only). RASAero II's own recovery model was not run (the VM is reserved for another task).
* **Apogee**: the descent flight is the headline flight; `descent::evaluate` asserts the two apogees equal to 1e-9 m, and the scorecard JSON of the unmodified HEAD build and this one agree on every apogee key of all 42 flight rows.

## Reproduce

```text
tools/flight-comparison/coast-logs/fetch-logs.sh <dir>
LFL_LOGS=<dir> python3 tools/flight-comparison/coast-logs/descent.py      # the measured numbers
cargo run --release -p bowshock-sim --example scorecard                  # docs/validation.md "Descent rate and descent time"
cargo test -p bowshock-sim --release --test scorecard_regression         # the consistency tests
```
