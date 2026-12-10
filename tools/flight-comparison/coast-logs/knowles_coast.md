# Vern Knowles' Angelfire GPS tracks against the boost and coast of the scorecard's flights

Made by `knowles_coast.py` at HEAD `320c7ea` plus the working tree (method in the script's header and `docs/research/fresh-holdout-bias.md` section 4). Tracks: `fetch-knowles.sh`.

## 1. Speed of the model against the track, at the same height

| flight | model / GPS at 100 / 250 / 500 / 1000 / 1500 m | model burnout height m |
|---|---|---|
| vk-angelfire-2006-m1419w | - / 0.43 / 1.10 / - / 1.04 | 1494 |
| vk-angelfire-2006-l952w | 1.04 / 1.05 / 1.04 / 1.13 / 1.39 | 773 |
| vk-angelfire-2007-m1419w-a | 1.00 / 1.03 / 1.06 / 1.12 / 1.18 | 1395 |
| vk-angelfire-2007-m1419w-b | 0.49 / 0.98 / 1.04 / 1.12 / 1.18 | 1382 |
| vk-angelfire-2008-m2500gg | 1.16 / 1.19 / 1.16 / 1.13 / 1.15 | 487 |

## 2. The model's coast from a state, against the GPS apogee (m above the pad)

Columns: the GPS apogee; the method check (the point mass from the model's own burnout state, against the model's own apogee); (b) from the GPS speed at the model's burnout height; (c) from the maximum of the GPS speed (a parabola through the speeds within 150 m of it), a lower bound because the motor's tail still pushes there; (d), (e) as (b) with the burnout mass 10 % and 20 % above the recorded one. Percent is against the GPS apogee.

| flight | GPS apogee | method check | (b) GPS state at the model's burnout | (c) GPS speed maximum | (d) mass +10 % | (e) mass +20 % |
|---|---|---|---|---|---|---|
| vk-angelfire-2006-m1419w (track not used: gaps in the boost) | 3054 | 3829 (+0.3 % of the model's own 3816) | 3704 (+21.3 %) from 255 m/s at 1494 m | 4464 (+46.1 %) from 375 m/s at 847 m | 3768 (+23.3 %) | 3824 (+25.2 %) |
| vk-angelfire-2006-l952w | 1627 | 1834 (+1.0 % of the model's own 1816) | 1659 (+2.0 %) from 143 m/s at 773 m | 1608 (-1.2 %) from 160 m/s at 533 m | 1670 (+2.7 %) | 1680 (+3.2 %) |
| vk-angelfire-2007-m1419w-a | 3148 | 3681 (+0.4 % of the model's own 3667) | 3172 (+0.8 %) from 214 m/s at 1395 m | 3044 (-3.3 %) from 244 m/s at 900 m | 3209 (+2.0 %) | 3242 (+3.0 %) |
| vk-angelfire-2007-m1419w-b | 3148 | 3585 (+0.0 % of the model's own 3585) | 3112 (-1.2 %) from 212 m/s at 1382 m | 2904 (-7.8 %) from 241 m/s at 815 m | 3149 (+0.0 %) | 3181 (+1.0 %) |
| vk-angelfire-2008-m2500gg | 3180 | 3521 (+0.2 % of the model's own 3516) | 2951 (-7.2 %) from 273 m/s at 487 m | 3026 (-4.8 %) from 275 m/s at 535 m | 3026 (-4.8 %) | 3093 (-2.7 %) |

## 3. Lean

| flight | apogee downrange | horizontal speed at apogee m/s | v^2/2g as % of the apogee height |
|---|---|---|---|
| vk-angelfire-2006-m1419w | 1011 m (33 %) | 53.9 | 4.9 |
| vk-angelfire-2006-l952w | 576 m (35 %) | 30.5 | 2.9 |
| vk-angelfire-2007-m1419w-a | 894 m (28 %) | 32.6 | 1.7 |
| vk-angelfire-2007-m1419w-b | 593 m (19 %) | 20.3 | 0.7 |
| vk-angelfire-2008-m2500gg | 169 m (5 %) | 7.5 | 0.1 |
