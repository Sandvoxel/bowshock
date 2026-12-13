# How accurate is Bowshock?

A short summary. Every number below comes from a generated table (marked) or a linked document; the detail behind each is in
[validation.md](validation.md) (the scorecard) and [aero-changelog.md](aero-changelog.md) (every model change with its before and after).

## In short

- **Stability:** against wind-tunnel and free-flight data, Bowshock's lift slope is within about 8 % and its centre of pressure
  within about 0.5 calibers on data it was not tuned on. Where it is off, the centre of pressure is usually too far **forward**: it
  reports less stability than the rocket has, the safe direction.
- **Drag:** total drag within about 8 % on training data and 14 % on held-out data; transonic drag (Mach 0.8–1.2) is the weakest.
- **Apogee:** on the 35 flights it was not tuned on, Bowshock reads about **11 % high** on average (21 training flights: 6 %). Part of
  that is mass: design files are usually lighter than the rocket that flew.
- **Uncertainty bands:** the app's 90 % range held 92 % of measured apogees (87 % of held-out ones).

Bowshock is pre-alpha: check the margin and apogee independently before you fly.

## How the data are split

Every dataset is **training** (the model may be tuned on it), **holdout** (scored on every run, never tuned on; read it as "not
tuned on", not "never seen") or **sealed** (scored once per release). Judge the model by the holdout columns. The full split, and a
log of every time holdout data influenced a decision, is in [validation.md](validation.md).

## Against wind-tunnel and free-flight data

Mean % error and bias by quantity and Mach band. 44 configurations from published NACA, NASA, AEDC and DREV reports.

<!-- table:bands -->
| quantity | band (Mach) | holdout n | holdout mean % | holdout bias | training n | training mean % | training bias |
|---|---|---|---|---|---|---|---|
| CNα (/rad) | < 0.8 | 36 | 7.7 | +0.281 | 46 | 15.9 | −0.642 |
| | 0.8-1.2 | 57 | 8.6 | +0.005 | 89 | 13.0 | −0.294 |
| | 1.2-2.5 | 69 | 5.6 | −0.136 | 93 | 6.7 | +0.162 |
| | 2.5-5 | 93 | 9.4 | −0.118 | 53 | 7.8 | −0.342 |
| | **all** | **255** | **7.9** | −0.039 | 281 | 10.4 | −0.209 |
| Xcp (cal from nose) | < 0.8 | 47 | 12.9 | −0.367 | 51 | 7.5 | −0.594 |
| | 0.8-1.2 | 57 | 18.5 | −0.806 | 94 | 8.6 | −0.611 |
| | 1.2-2.5 | 69 | 7.7 | −0.388 | 101 | 7.4 | −0.015 |
| | 2.5-5 | 97 | 8.5 | −0.293 | 49 | 3.0 | +0.014 |
| | **all** | **270** | **11.2** (0.54 cal mean) | −0.438 | 295 | 7.1 | −0.300 |
| CD0 (total drag, with base) | < 0.8 | 2 | 9.1 | +0.028 | 19 | 12.5 | +0.023 |
| | 0.8-1.2 | 87 | 16.2 | +0.052 | 278 | 7.3 | +0.000 |
| | 1.2-2.5 | 74 | 12.1 | −0.015 | 141 | 8.7 | +0.008 |
| | 2.5-5 | 15 | 11.3 | −0.022 | 31 | 10.2 | −0.032 |
| | **all** | **178** | **14.0** | +0.017 | 478 | 8.1 | +0.001 |
| CA (axial force without base) | < 0.8 | 35 | 11.0 | +0.014 | 95 | 19.7 | +0.008 |
| | 0.8-1.2 | 59 | 7.4 | +0.007 | 168 | 15.0 | −0.027 |
| | 1.2-2.5 | 58 | 7.0 | −0.009 | 96 | 8.6 | +0.012 |
| | 2.5-5 | 47 | 7.7 | −0.005 | 23 | 7.8 | −0.019 |
| | **all** | **199** | **8.0** | +0.001 | 382 | 14.1 | −0.008 |
| nose pressure drag | all bands | 6 | 4.4 | −0.001 | 212 | 1.1 | −0.000 |
<!-- /table -->

## Against real flights

Apogee error by peak Mach, then by how well the flight's mass is known.

<!-- table:apogee-bands -->
| split | peak-Mach band | n | mean \|error\| | bias | worst |
|---|---|---|---|---|---|
| holdout | subsonic | 16 | 9.8 | +8.9 | 33.2 |
| | transonic | 13 | 14.2 | +13.1 | 31.0 |
| | supersonic | 4 | 5.2 | −0.3 | 8.3 |
| | high (> 2.5) | 2 | 17.7 | +17.7 | 20.3 |
| | **all** | **35** | **11.4** | **+9.9** | 33.2 |
| training | subsonic | 3 | 5.9 | −5.8 | 14.8 |
| | transonic | 8 | 6.4 | +6.4 | 19.1 |
| | supersonic | 8 | 5.3 | +5.3 | 13.5 |
| | high | 2 | 7.3 | +0.1 | 7.5 |
| | **all** | **21** | **6.0** | **+3.6** | 19.1 |
<!-- /table -->

<!-- table:apogee-mass -->
| split | mass | n | mean \|error\| | bias | worst |
|---|---|---|---|---|---|
| holdout | launch weight recorded for the flight | 27 | 10.6 | +8.7 | 33.2 |
| holdout | dry weighed (Goblin 10) | 1 | 14.2 | +14.2 | 14.2 |
| holdout | design file (`.ork` flights) | 7 | 14.0 | +14.0 | 25.1 |
| training | launch weight recorded | 7 | 5.4 | −1.7 | 14.8 |
| training | **dry weighed** (the 13 Harvey Mudd course flights: 7 E190 at +7.5 %, 6 Adventurer at +5.3 %) | 13 | 6.5 | +6.5 | 19.1 |
| training | design file (Wildhorn) | 1 | 3.6 | +3.6 | 3.6 |
<!-- /table -->

How often the measured apogee falls inside the app's uncertainty band, as each source of uncertainty is added:

<!-- table:coverage -->
| dispersion | inside 68 % | inside 90 % | holdout (68 / 90 %, n 30) |
|---|---|---|---|
| thrust 3 % + dry mass 2 % | 0.34 | 0.46 | 0.27 / 0.37 |
| + scalar drag 5 % | 0.38 | 0.50 | 0.27 / 0.40 |
| + aero model form | **0.72** | **0.88** | 0.60 / 0.80 |
| + aero model form, thrust centred 2.7 % below the certified impulse (the app) | 0.76 | 0.92 | 0.67 / 0.87 |
<!-- /table -->

## Known weak spots

- **Transonic drag** (Mach 0.8–1.2) and the **transonic centre of pressure** have the largest errors.
- **Supersonic apogees** of a few flights (Proteus 6, Qu8k) depend on drag the design does not show (finish, protuberances).
- **Descent and drift** are simpler than the ascent; parachute drag varies about 20 % between canopies
  ([research/descent-and-drift.md](research/descent-and-drift.md)).
- **Outside the data:** above Mach 2.5, airfoil fins above Mach 1.9, tube fins, fins on pods and boattails behind fins have no
  measurements; the app marks such flights.

## Check it yourself

```sh
cargo run --release -p bowshock-sim --example scorecard          # the scorecard: docs/validation.md
cargo xtask accuracy-tables                                      # the tables of this page
cargo xtask regenerate                                           # everything
```
