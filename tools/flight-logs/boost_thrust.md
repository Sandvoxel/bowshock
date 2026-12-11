### Thrust from the logged acceleration

| flight | logger | impulse, measured / certified N s | ratio | model's impulse / certified | time above 5 % of peak, measured / curve s | 10-90 % of impulse, measured / curve s | drag share of the impulse | residual after burnout N | rail exit, measured / model m/s |
|---|---|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | Teensy | 1116 / 1115 | 1.000 | 1.013 | 2.14 / 2.04 (+5 %) | 1.42 / 1.35 (+5 %) | 9.7 % | -3 | 41.5 / 39.6 |
| hmc-adventurer-2022-j825r | Teensy | 955 / 975 | 0.979 | 1.008 | 1.12 / 1.07 (+5 %) | 0.81 / 0.79 (+3 %) | 4.0 % | -2 | 48.2 / 47.7 |
| hmc-adventurer-2022-j570w | Teensy | 951 / 973 | 0.978 | 1.013 | 2.23 / 1.93 (+16 %) | 1.45 / 1.25 (+15 %) | 9.2 % | +4 | 43.1 / 45.4 |
| hmc-adventurer-2022-j530-b | Teensy | 1084 / 1115 | 0.972 | 1.013 | 2.30 / 2.04 (+13 %) | 1.32 / 1.35 (-2 %) | 10.6 % | -2 | 39.5 / 39.6 |
| wert-prometheus-2022 | TeleMetrum | 7312 / 7579 | 0.965 | 1.023 | 4.90 / 4.86 (+1 %) | 3.68 / 3.61 (+2 %) | 6.4 % | -10 | 28.1 / 27.4 |
| wert-prometheus-2022 | TeleMega | 7486 / 7579 | 0.988 | 1.023 | 4.94 / 4.86 (+2 %) | 3.68 / 3.61 (+2 %) | 6.5 % | -4 | 28.5 / 27.4 |
| hyperion-ii | TeleMega | 6578 / 7450 | 0.883 | 1.007 | 3.05 / 2.98 (+2 %) | 2.33 / 2.17 (+7 %) | 3.8 % | -24 | 29.5 / 33.3 |
| hyperion-ii | Blue Raven | 6430 / 7450 | 0.863 | 1.007 | 3.28 / 2.98 (+10 %) | 2.35 / 2.17 (+8 %) | 3.8 % | -18 | 28.5 / 33.3 |

### Where the speed 0.5 s after burnout comes from

| flight | logger | model m/s | replay of the model | certified curve, no ambient-pressure term | that curve at the measured impulse | measured thrust | ambient-pressure term | impulse per unit mass | shape and timing | total |
|---|---|---|---|---|---|---|---|---|---|---|
| hmc-adventurer-2022-j530-a | Teensy | 335.9 | 335.8 | 331.5 | 331.3 | 331.9 | +1.3 % | +0.1 % | -0.2 % | +1.2 % |
| hmc-adventurer-2022-j825r | Teensy | 322.1 | 321.9 | 319.3 | 312.8 | 313.1 | +0.8 % | +2.1 % | -0.1 % | +2.8 % |
| hmc-adventurer-2022-j570w | Teensy | 300.2 | 300.2 | 296.2 | 289.9 | 293.4 | +1.4 % | +2.1 % | -1.2 % | +2.3 % |
| hmc-adventurer-2022-j530-b | Teensy | 335.3 | 335.3 | 330.9 | 322.2 | 321.8 | +1.4 % | +2.7 % | +0.1 % | +4.2 % |
| wert-prometheus-2022 | TeleMetrum | 325.2 | 325.2 | 317.4 | 305.5 | 305.1 | +2.6 % | +3.9 % | +0.1 % | +6.6 % |
| wert-prometheus-2022 | TeleMega | 325.2 | 325.2 | 317.4 | 313.2 | 313.5 | +2.5 % | +1.3 % | -0.1 % | +3.7 % |
| hyperion-ii | TeleMega | 311.5 | 311.6 | 309.3 | 271.5 | 272.8 | +0.8 % | +13.8 % | -0.5 % | +14.2 % |
| hyperion-ii | Blue Raven | 311.5 | 311.6 | 309.3 | 265.3 | 269.0 | +0.9 % | +16.3 % | -1.4 % | +15.8 % |

### Instrument checks

* hmc-adventurer-2022-j530-a, Teensy: forward 335.4, backward from apogee 334.0 m/s at burnout + 0.4 s; height at apogee 3246 m.
* hmc-adventurer-2022-j825r, Teensy: forward 316.9, backward from apogee 315.8 m/s at burnout + 0.4 s; height at apogee 2788 m.
* hmc-adventurer-2022-j570w, Teensy: forward 297.4, backward from apogee 300.5 m/s at burnout + 0.4 s; height at apogee 2886 m.
* hmc-adventurer-2022-j530-b, Teensy: forward 326.1, backward from apogee 320.8 m/s at burnout + 0.4 s; height at apogee 3191 m.
* wert-prometheus-2022, TeleMetrum: peak 318.7 m/s; GPS heights 12-28 s are 1.012 of the integrated height (GPS lag 0.69 s).
* wert-prometheus-2022, TeleMega: peak 327.5 m/s; GPS heights 12-28 s are 0.979 of the integrated height (GPS lag 0.47 s).
* hyperion-ii, TeleMega: peak 282.7 m/s (gravity along the Blue Raven's tilt); GPS heights 10-23 s are 1.016 of the integrated height (GPS lag 0.80 s).
* hyperion-ii, Blue Raven: peak 273.3 m/s; GPS heights 10-23 s are 1.010 of its inertial height (GPS lag 0.62 s).
