# DeMar 1995 (NAR R&D, NARAM-37): a BT-20 model rocket with and without a launch lug in a teaching wind tunnel

**Split:** training

## Registry notes

* **Source.** John S. DeMar (NAR 52094), "Model Rocket Drag Analysis using a Computerized Wind Tunnel", NAR Research & Development report, 2nd place NARAM-37, July 1995 (https://www.rocketmime.com/rockets/ModelRocketDragAnalysis.pdf), section 2.5 "Launch Lug Effects". The only measurement of a launch lug's drag found (2026-12-10): Gregorek's Estes TR-11 (1970) treats the lug "all with theory, since not too many aerodynamic tests have been conducted on soda straws"; Van Milligan's NARCON 2017 lug, button and guide study and *Peak of Flight* 647 are CFD.
* **What was measured.** A Jet Stream 500 teaching tunnel (test section 5.25 x 5.25 x 16 in, to 80 mph), drag on a strain-gauge load cell, three readings averaged, the mount's drag subtracted. Model 2 (BT-20, 10 in, elliptical nose, rounded fins, one coat of primer and one of paint) read 3.3 / 7.7 / 10 g at 80 / 100 / 120 km/h; model 8, the same with a "1/8th inch inside diameter lug (2 inches long)", 6.3 / 9.7 / 13 g; model 9 with two wire loops 5.3 / 9.3 / 11.7 g. "The addition of a launch lug added 29 % to the Cd and the wire loops added 18 %."
* **Quantity.** `CD_prot`: (drag with the lug - drag without) over the dynamic pressure (air of 1.18 kg/m^3: 25 C, the report's own temperature; its formula uses 1.29) and the disc of the lug's outer diameter, 0.17 in assumed (not printed). 3.0 / 2.0 / 3.0 g are 6.9 / 2.9 / 3.1 discs.
* **Reference only (`use=reference`), for four reasons.** (1) The readings are thirds of a gram: the balance resolves 0.5 to 1 g ("a resolution of about 0.5 gm"), each difference is good to about 0.6 g, a fifth of itself or more. (2) The model's own coefficient is not steady: 0.50 / 0.75 / 0.68 at the three speeds, and at 80 km/h the lug "adds" as many grams as at 120 km/h with 44 % of the dynamic pressure, i.e. 6.9 discs: that is the lug changing the flow on the body (transition or separation at a Reynolds number of 3.6e5 to 5.4e5 on the length, where the unfinished model read 13 to 80 % above the painted one), not the lug's own drag. (3) The reference area, the fin count and the lug's dimensions are not given consistently (the BT-20 rows use 2.0 cm^2 where the tube is 2.74). (4) Reynolds numbers 10 to 100 times below a flight's. It is kept in the registry because it is the only one, as an upper bound: about 3 discs at the two higher speeds, with whatever the lug did to the body's boundary layer in it.
* **Reynolds number.** `reynolds` is per metre, air at 25 C (1.56e-5 m^2/s).
* **Uncertainty.** 0.6 g (own estimate: two means of three readings of 0.5 to 1 g resolution), 0.6 to 1.4 discs.

## Split assignment

Training, by decision: added on 2026-12-10 with `gaudet-winter-rae-tm1538-cylinders` for the question of the lug and rail-guide drag (`docs/research/rail-guides.md`); every row is reference only, so it enters no statistic and no fit.
