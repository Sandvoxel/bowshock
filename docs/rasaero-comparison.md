# Bowshock vs RASAero II

How do Bowshock's aerodynamics compare to RASAero II's on the same rockets? Measured with RASAero II 1.0.2.0 (Rogers Aeroscience, run under CrossOver), the
exporter `bowshock_model::cdx1` (the Analyze **Export > RASAero .CDX1** button writes the same file) and the `compare_rasaero` example of `bowshock-sim`.
This revision follows the rework of the supersonic aerodynamics (finite-span fin lift and CP, exact cone and shock-expansion nose drag, fin drag on the fin's own
chord, Jorgensen crossflow body lift; `docs/aero-references.md` lists each method with its published source) and the correction of the exporter's launch-guide
dimensions (below): the tables are re-measured, the sweep now goes to Mach 4, and the section *What this revision changed* gives before and after.
The rockets are those of [docs/openrocket-comparison.md](openrocket-comparison.md), so OpenRocket's numbers join as a third opinion below. Everything here is
reproduced by

```sh
tools/compare-rasaero/run.sh [workdir]     # full tables land in <workdir>/comparison.md (a copy: docs/rasaero-comparison-tables.md)
```

`run.sh` drives RASAero II's own window with the mouse and keyboard (it has no command line) for about half a minute per rocket; see `tools/compare-rasaero/drive.sh`.
`SKIP_RASAERO=1` reuses the CSVs already in the workdir.

## Method

* **Same rocket.** Each `.ork` of the OpenRocket comparison is loaded by Bowshock's importer (`bowshock_model::ork`) and written as a `.CDX1` by `bowshock_model::cdx1`.
  RASAero II opens every file (checked by opening each and looking at its drawing and its reference area `Sref`: 0.761 in² for the 25 mm rocket, 29.899 in² for the 6.17 in
  Spaceport final). The mapping, in the module docs of `cdx1`:

  | Bowshock | RASAero II |
  |---|---|
  | nose cone: shape, length, base diameter, tip radius | `NoseCone`: `Conical`, `Tangent Ogive`, `Von Karman Ogive`, `Power Law` (exponent), `LV-Haack`, `Parabolic`, `Elliptical`; `BluntRadius` |
  | body tube, transition, boattail | `BodyTube`, `Transition`, `BoatTail` (also in the tube's `Boattail*` fields, as RASAero II saves it) |
  | stages | the top stage is the sustainer, each stage below a `Booster` (at most two): its leading transition is `ShoulderLength`, its tubes merged into one |
  | trapezoidal fin set | `Fin`: count, root and tip chord, span, sweep, thickness, position from the tube's base |
  | fin section | square `Square`, rounded `Rounded`, airfoil `Subsonic NACA`, double wedge `Double Wedge`, hexagonal `Hexagonal` (wedge length = fraction of the mean chord), biconvex `Biconvex` |
  | finish | the nearest of RASAero II's eight sand roughnesses (the whole rocket has one) |
  | rail buttons, launch lugs | `RailGuide*`, `LaunchLug*` of the tube |

  What RASAero II cannot hold is reported by the exporter (the status line and the file's *Options > Comments* in the app; `Export::warnings` in the library) and never dropped
  silently: pods, strap-on boosters and tube fins (the three rockets with pods, *Pods, airframes and winglets*, *Pods, powered* and *Tube fin rocket*, **are not
  compared**), a third booster (more than a sustainer and two boosters), elliptical and freeform fins (written as the trapezoid of the same area, span and root chord), fins on
  a transition, a second fin set on a booster, a transition inside a booster, a boattail between stages, a finless booster (RASAero II requires fins: a 0.01 in set is written), drag
  overrides, a finish with no roughness of its own, and the number of launch lugs or rail guides. **RASAero II always models two lugs and two rail guides** (its manual, p. 19 and 21: "enter the diameter
  and height for one rail guide ... the program models drag for two", and the same for the launch lug), so a rocket with another number is written as *the pair whose total frontal area equals the
  rocket's*: lug diameter `sqrt(sum n d^2 / 2)`, rail guide diameter and height both scaled by `sqrt(sum n d h / (2 d1 h1))` (earlier revisions wrote the dimensions of one guide, which RASAero II charged twice:
  the 7 mm lug of the simple rocket cost 0.451 of Cd instead of 0.225). The six rockets compared carry
  only two such notes: *Regular paint, 60 µm, is written as Rough Camouflage Paint, 30.5 µm* (all six), and one rail guide per stage on the Spaceport final and one launch lug on the
  simple rockets, written as the equal-area pair. RASAero II was re-run on the four files this changes (the two simple rockets, the half-lug variant and the Spaceport final).
* **Same conditions.** ISA sea level, alpha 0, Mach 0.1-4.0 in steps of 0.01 (RASAero II's own grid; its CSV runs to Mach 25). **Reynolds number:** RASAero II's CSV carries its Reynolds number
  per Mach number; it is ISA sea level and the length of the rocket (the whole vehicle for the *Sustainer+Booster* table of a staged rocket), and equals `Mach a L / ν` of Bowshock's
  atmosphere to 0.00 % on all six rockets, so Bowshock is run on RASAero II's column. **Flow and finish:** RASAero II's `Turbulence` True (fully turbulent skin friction) and the
  roughness of the surface it was told, 30.5 µm; Bowshock's default is fully turbulent, and its roughness is set to the same 30.5 µm on every surface. (RASAero II's default,
  smooth with laminar-to-turbulent transition, is run for the bare-body variants below.) **Reference area:** the largest cross-section in both. **Staged rockets:** RASAero II's
  *Sustainer+Booster*. **Power-on:** the nozzle exit diameter Bowshock's drag uses for each stage's motor is written to RASAero II's simulation (with a placeholder motor of its
  own database, harness only: the app's export leaves the simulation list empty, the motors are chosen in RASAero II).
* **Quantities.** `CD Power-Off` and `CD Power-On`; CNα: RASAero II's `CNalpha (0 to 4 deg)`, which is the linear Barrowman slope below Mach 1 (its CN is linear in alpha;
  the Rogers viscous term is off) and, above Mach 1, the secant to 4 degrees including a viscous crossflow term (its `CN Potential` column is the slope without it), against Bowshock's slope at alpha 0
  and, beside it, at 4 degrees (which includes Bowshock's own crossflow body lift, see below); CP in inches from the nose tip against Bowshock's CP at alpha 0.
* Differences are Bowshock relative to RASAero II. "cal" is calibers of the reference diameter.

## Results

Worst case over the sweep (Mach 0.1-4.0; the transonic band, 0.8-1.2, is in "all" but in neither column):

| rocket | worst Cd power-off Δ (all) | Mach ≤ 0.8 | Mach ≥ 1.2 | mean \|Cd Δ\| | worst Cd power-on Δ | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 |
|---|---|---|---|---|---|---|---|
| A simple model rocket | -42.3% | -34.9% | -42.3% | 35.8 % | -42.5% | +6.4% / -10.2% | +0.202 / -0.586 |
| simple rocket, conical nose | -42.7% | -34.2% | -42.7% | 35.8 % | -42.9% | +6.4% / -9.1% | +0.194 / -0.649 |
| Dual parachute deployment | -36.9% | -28.8% | -36.9% | 27.8 % | -37.2% | +4.8% / -7.0% | +0.219 / -0.837 |
| Two-stage rocket | -38.8% | -33.2% | -38.8% | 30.9 % | -38.8% | +17.2% / -13.6% | +0.233 / -0.780 |
| **Spaceport final** (user) | -24.6% | -20.0% | -24.6% | 20.9 % | -25.7% | +5.0% / +25.6% | +0.212 / +0.677 |
| **Spaceport subscale Rev 4** (user) | +19.9% | -8.2% | -13.9% | 9.9 % | +18.7% | +8.9% / +24.9% | +0.260 / +0.818 |

Static aerodynamics, alpha 0 (the rockets above; Cd on the reference area; CP in inches from the nose tip; the full tables, with Bowshock's drag by source, are in
`docs/rasaero-comparison-tables.md`):

| rocket | Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | CNα BS at 4° | CP RAS (in) | CP BS (in) | ΔCP (cal) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A simple model rocket | 0.3 | 0.9614 | 0.6358 | -33.9% | 0.9543 | 0.6188 | -35.2% | 11.876 | 11.970 | +0.8% | 13.061 | 12.57 | 12.59 | +0.016 |
| A simple model rocket | 0.8 | 0.9642 | 0.7285 | -24.4% | 0.9540 | 0.7022 | -26.4% | 11.876 | 12.636 | +6.4% | 13.781 | 12.57 | 12.77 | +0.202 |
| A simple model rocket | 1.2 | 1.3773 | 0.9490 | -31.1% | 1.3581 | 0.9220 | -32.1% | 19.215 | 18.922 | -1.5% | 20.269 | 13.27 | 13.25 | -0.019 |
| A simple model rocket | 2 | 1.1531 | 0.7399 | -35.8% | 1.1338 | 0.7237 | -36.2% | 16.769 | 15.064 | -10.2% | 16.673 | 13.07 | 13.14 | +0.068 |
| A simple model rocket | 3 | 0.9960 | 0.6085 | -38.9% | 0.9799 | 0.5977 | -39.0% | 13.052 | 12.104 | -7.3% | 13.730 | 12.36 | 11.89 | -0.481 |
| A simple model rocket | 4 | 0.9196 | 0.5302 | -42.3% | 0.9085 | 0.5221 | -42.5% | 11.027 | 9.943 | -9.8% | 11.611 | 11.71 | 11.13 | -0.586 |
| simple rocket, conical nose | 0.3 | 0.9495 | 0.6352 | -33.1% | 0.9424 | 0.6181 | -34.4% | 11.876 | 11.970 | +0.8% | 13.011 | 12.71 | 12.72 | +0.016 |
| simple rocket, conical nose | 0.8 | 0.9525 | 0.7286 | -23.5% | 0.9423 | 0.7023 | -25.5% | 11.876 | 12.636 | +6.4% | 13.728 | 12.71 | 12.90 | +0.194 |
| simple rocket, conical nose | 1.2 | 1.3797 | 0.9540 | -30.8% | 1.3605 | 0.9270 | -31.9% | 18.951 | 18.922 | -0.2% | 20.207 | 13.48 | 13.34 | -0.146 |
| simple rocket, conical nose | 2 | 1.1459 | 0.7320 | -36.1% | 1.1266 | 0.7158 | -36.5% | 16.547 | 15.064 | -9.0% | 16.601 | 13.28 | 13.24 | -0.033 |
| simple rocket, conical nose | 3 | 0.9850 | 0.5984 | -39.2% | 0.9690 | 0.5876 | -39.4% | 12.786 | 12.104 | -5.3% | 13.658 | 12.59 | 12.02 | -0.583 |
| simple rocket, conical nose | 4 | 0.9068 | 0.5197 | -42.7% | 0.8956 | 0.5116 | -42.9% | 10.659 | 9.943 | -6.7% | 11.539 | 11.93 | 11.29 | -0.649 |
| Dual parachute deployment | 0.3 | 1.1434 | 0.8573 | -25.0% | 1.1277 | 0.8193 | -27.3% | 14.621 | 14.711 | +0.6% | 16.767 | 47.39 | 47.43 | +0.018 |
| Dual parachute deployment | 0.8 | 1.0194 | 0.9437 | -7.4% | 0.9966 | 0.8852 | -11.2% | 14.621 | 15.327 | +4.8% | 17.407 | 47.39 | 47.88 | +0.219 |
| Dual parachute deployment | 1.2 | 1.3841 | 1.0494 | -24.2% | 1.3415 | 0.9894 | -26.2% | 23.026 | 23.815 | +3.4% | 26.158 | 49.41 | 49.86 | +0.200 |
| Dual parachute deployment | 2 | 1.1678 | 0.8378 | -28.3% | 1.1249 | 0.8018 | -28.7% | 19.582 | 18.234 | -6.9% | 20.827 | 48.36 | 49.13 | +0.347 |
| Dual parachute deployment | 3 | 1.0319 | 0.6854 | -33.6% | 0.9963 | 0.6614 | -33.6% | 14.435 | 13.801 | -4.4% | 16.021 | 45.65 | 44.36 | -0.579 |
| Dual parachute deployment | 4 | 0.9496 | 0.5987 | -36.9% | 0.9248 | 0.5807 | -37.2% | 11.779 | 11.170 | -5.2% | 12.791 | 43.17 | 41.31 | -0.837 |
| Two-stage rocket | 0.3 | 1.3557 | 0.9608 | -29.1% | 1.3537 | 0.9562 | -29.4% | 28.536 | 29.064 | +1.9% | 30.628 | 60.64 | 60.72 | +0.020 |
| Two-stage rocket | 0.8 | 1.1300 | 1.0664 | -5.6% | 1.1272 | 1.0593 | -6.0% | 28.536 | 33.435 | +17.2% | 35.015 | 60.64 | 61.57 | +0.233 |
| Two-stage rocket | 1.2 | 1.7934 | 1.2945 | -27.8% | 1.7882 | 1.2872 | -28.0% | 48.725 | 48.145 | -1.2% | 49.833 | 62.57 | 63.02 | +0.113 |
| Two-stage rocket | 2 | 1.6475 | 1.1008 | -33.2% | 1.6423 | 1.0964 | -33.2% | 25.632 | 22.284 | -13.1% | 23.760 | 59.20 | 59.59 | +0.097 |
| Two-stage rocket | 3 | 1.5127 | 0.9529 | -37.0% | 1.5084 | 0.9500 | -37.0% | 17.738 | 15.471 | -12.8% | 16.010 | 55.58 | 53.35 | -0.557 |
| Two-stage rocket | 4 | 1.4207 | 0.8700 | -38.8% | 1.4177 | 0.8678 | -38.8% | 13.986 | 12.214 | -12.7% | 12.787 | 53.07 | 49.95 | -0.780 |
| **Spaceport final** (user) | 0.3 | 0.8252 | 0.6686 | -19.0% | 0.8115 | 0.6357 | -21.7% | 18.506 | 18.626 | +0.6% | 21.256 | 138.41 | 138.54 | +0.020 |
| **Spaceport final** (user) | 0.8 | 0.8980 | 0.7479 | -16.7% | 0.8782 | 0.6970 | -20.6% | 18.506 | 19.441 | +5.0% | 21.875 | 138.41 | 139.72 | +0.212 |
| **Spaceport final** (user) | 1.2 | 1.0545 | 0.8695 | -17.5% | 1.0175 | 0.8173 | -19.7% | 25.761 | 31.541 | +22.4% | 33.701 | 141.38 | 144.91 | +0.573 |
| **Spaceport final** (user) | 2 | 0.8586 | 0.6827 | -20.5% | 0.8213 | 0.6514 | -20.7% | 22.342 | 25.565 | +14.4% | 26.363 | 137.83 | 141.76 | +0.638 |
| **Spaceport final** (user) | 3 | 0.7097 | 0.5460 | -23.1% | 0.6788 | 0.5251 | -22.6% | 16.606 | 18.783 | +13.1% | 19.655 | 131.25 | 131.75 | +0.081 |
| **Spaceport final** (user) | 4 | 0.6279 | 0.4733 | -24.6% | 0.6063 | 0.4577 | -24.5% | 13.402 | 14.721 | +9.8% | 15.767 | 125.11 | 124.55 | -0.089 |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.7226 | 0.6790 | -6.0% | 0.7157 | 0.6625 | -7.4% | 16.750 | 16.928 | +1.1% | 19.547 | 67.14 | 67.22 | +0.027 |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.7559 | 0.8049 | +6.5% | 0.7459 | 0.7794 | +4.5% | 16.750 | 18.236 | +8.9% | 20.888 | 67.14 | 67.92 | +0.260 |
| **Spaceport subscale Rev 4** (user) | 1.2 | 1.1373 | 1.0690 | -6.0% | 1.1187 | 1.0428 | -6.8% | 24.587 | 30.718 | +24.9% | 33.660 | 68.97 | 71.02 | +0.685 |
| **Spaceport subscale Rev 4** (user) | 2 | 0.9429 | 0.8443 | -10.5% | 0.9242 | 0.8286 | -10.3% | 17.585 | 18.090 | +2.9% | 20.965 | 65.37 | 67.56 | +0.731 |
| **Spaceport subscale Rev 4** (user) | 3 | 0.7897 | 0.6930 | -12.2% | 0.7742 | 0.6825 | -11.8% | 12.717 | 13.006 | +2.3% | 14.915 | 60.14 | 59.15 | -0.333 |
| **Spaceport subscale Rev 4** (user) | 4 | 0.7052 | 0.6079 | -13.8% | 0.6943 | 0.6001 | -13.6% | 10.429 | 10.402 | -0.3% | 11.219 | 55.71 | 54.13 | -0.528 |

Three-way, alpha 0, power-off (OpenRocket 23.09's numbers from `docs/openrocket-comparison.md`'s harness, first flown configuration, now run to Mach 4; CP in metres from the nose tip):

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| Dual parachute deployment | 0.3 | 0.8148 \| 0.8573 \| 1.1434 | 14.71 \| 14.71 \| 14.62 | 1.2047 \| 1.2047 \| 1.2037 | +5.2% | -25.0% | +40.3% |
| Dual parachute deployment | 0.8 | 0.8969 \| 0.9437 \| 1.0194 | 15.33 \| 15.33 \| 14.62 | 1.2161 \| 1.2161 \| 1.2037 | +5.2% | -7.4% | +13.7% |
| Dual parachute deployment | 1.2 | 0.9030 \| 1.0494 \| 1.3841 | 16.23 \| 23.82 \| 23.03 | 1.2347 \| 1.2665 \| 1.2551 | +16.2% | -24.2% | +53.3% |
| Dual parachute deployment | 2 | 0.7008 \| 0.8378 \| 1.1678 | 10.03 \| 18.23 \| 19.58 | 1.1457 \| 1.2479 \| 1.2283 | +19.6% | -28.3% | +66.6% |
| Dual parachute deployment | 3 | 0.5684 \| 0.6854 \| 1.0319 | 6.92 \| 13.80 \| 14.44 | 1.0340 \| 1.1268 \| 1.1596 | +20.6% | -33.6% | +81.5% |
| Dual parachute deployment | 4 | 0.4822 \| 0.5987 \| 0.9496 | 5.59 \| 11.17 \| 11.78 | 0.9477 \| 1.0491 \| 1.0966 | +24.2% | -36.9% | +96.9% |
| simple rocket, conical nose | 0.3 | 0.6302 \| 0.6352 \| 0.9495 | 11.97 \| 11.97 \| 11.88 | 0.3231 \| 0.3232 \| 0.3227 | +0.8% | -33.1% | +50.7% |
| simple rocket, conical nose | 0.8 | 0.8091 \| 0.7286 \| 0.9525 | 12.64 \| 12.64 \| 11.88 | 0.3276 \| 0.3276 \| 0.3227 | -9.9% | -23.5% | +17.7% |
| simple rocket, conical nose | 1.2 | 0.9823 \| 0.9540 \| 1.3797 | 13.87 \| 18.92 \| 18.95 | 0.3357 \| 0.3387 \| 0.3424 | -2.9% | -30.8% | +40.4% |
| simple rocket, conical nose | 2 | 0.7412 \| 0.7320 \| 1.1459 | 8.96 \| 15.06 \| 16.55 | 0.3136 \| 0.3364 \| 0.3372 | -1.2% | -36.1% | +54.6% |
| simple rocket, conical nose | 3 | 0.6067 \| 0.5984 \| 0.9850 | 6.26 \| 12.10 \| 12.79 | 0.2839 \| 0.3053 \| 0.3198 | -1.4% | -39.2% | +62.4% |
| simple rocket, conical nose | 4 | 0.5285 \| 0.5197 \| 0.9068 | 5.11 \| 9.94 \| 10.66 | 0.2612 \| 0.2868 \| 0.3030 | -1.7% | -42.7% | +71.6% |
| A simple model rocket | 0.3 | 0.6339 \| 0.6358 \| 0.9614 | 11.97 \| 11.97 \| 11.88 | 0.3198 \| 0.3198 \| 0.3194 | +0.3% | -33.9% | +51.7% |
| A simple model rocket | 0.8 | 0.8046 \| 0.7285 \| 0.9642 | 12.64 \| 12.64 \| 11.88 | 0.3244 \| 0.3244 \| 0.3194 | -9.5% | -24.4% | +19.8% |
| A simple model rocket | 1.2 | 0.8798 \| 0.9490 \| 1.3773 | 13.87 \| 18.92 \| 19.22 | 0.3327 \| 0.3366 \| 0.3371 | +7.9% | -31.1% | +56.6% |
| A simple model rocket | 2 | 0.6821 \| 0.7399 \| 1.1531 | 8.96 \| 15.06 \| 16.77 | 0.3090 \| 0.3337 \| 0.3320 | +8.5% | -35.8% | +69.1% |
| A simple model rocket | 3 | 0.5583 \| 0.6085 \| 0.9960 | 6.26 \| 12.10 \| 13.05 | 0.2774 \| 0.3019 \| 0.3139 | +9.0% | -38.9% | +78.4% |
| A simple model rocket | 4 | 0.4841 \| 0.5302 \| 0.9196 | 5.11 \| 9.94 \| 11.03 | 0.2533 \| 0.2827 \| 0.2973 | +9.5% | -42.3% | +90.0% |
| **Spaceport final** (user) | 0.3 | 0.6377 \| 0.6686 \| 0.8252 | 18.63 \| 18.63 \| 18.51 | 3.5186 \| 3.5188 \| 3.5157 | +4.8% | -19.0% | +29.4% |
| **Spaceport final** (user) | 0.8 | 0.7549 \| 0.7479 \| 0.8980 | 19.44 \| 19.44 \| 18.51 | 3.5487 \| 3.5489 \| 3.5157 | -0.9% | -16.7% | +19.0% |
| **Spaceport final** (user) | 1.2 | 0.7838 \| 0.8695 \| 1.0545 | 21.00 \| 31.54 \| 25.76 | 3.5822 \| 3.6807 \| 3.5910 | +10.9% | -17.5% | +34.5% |
| **Spaceport final** (user) | 2 | 0.5849 \| 0.6827 \| 0.8586 | 13.18 \| 25.57 \| 22.34 | 3.3577 \| 3.6008 \| 3.5008 | +16.7% | -20.5% | +46.8% |
| **Spaceport final** (user) | 3 | 0.4558 \| 0.5460 \| 0.7097 | 8.84 \| 18.78 \| 16.61 | 3.1025 \| 3.3465 \| 3.3339 | +19.8% | -23.1% | +55.7% |
| **Spaceport final** (user) | 4 | 0.3767 \| 0.4733 \| 0.6279 | 7.00 \| 14.72 \| 13.40 | 2.8950 \| 3.1637 \| 3.1777 | +25.7% | -24.6% | +66.7% |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.6842 \| 0.6790 \| 0.7226 | 16.93 \| 16.93 \| 16.75 | 1.7074 \| 1.7075 \| 1.7054 | -0.8% | -6.0% | +5.6% |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.8625 \| 0.8049 \| 0.7559 | 18.24 \| 18.24 \| 16.75 | 1.7252 \| 1.7252 \| 1.7054 | -6.7% | +6.5% | -12.4% |
| **Spaceport subscale Rev 4** (user) | 1.2 | 0.9348 \| 1.0690 \| 1.1373 | 18.59 \| 30.72 \| 24.59 | 1.7372 \| 1.8040 \| 1.7518 | +14.4% | -6.0% | +21.7% |
| **Spaceport subscale Rev 4** (user) | 2 | 0.7472 \| 0.8443 \| 0.9429 | 9.12 \| 18.09 \| 17.59 | 1.5491 \| 1.7160 \| 1.6604 | +13.0% | -10.5% | +26.2% |
| **Spaceport subscale Rev 4** (user) | 3 | 0.6144 \| 0.6930 \| 0.7897 | 6.36 \| 13.01 \| 12.72 | 1.3782 \| 1.5023 \| 1.5277 | +12.8% | -12.2% | +28.5% |
| **Spaceport subscale Rev 4** (user) | 4 | 0.5325 \| 0.6079 \| 0.7052 | 5.18 \| 10.40 \| 10.43 | 1.2498 \| 1.3748 \| 1.4151 | +14.2% | -13.8% | +32.4% |
| Two-stage rocket | 0.3 | 0.8946 \| 0.9608 \| 1.3557 | 29.06 \| 29.06 \| 28.54 | 1.5423 \| 1.5423 \| 1.5403 | +7.4% | -29.1% | +51.5% |
| Two-stage rocket | 0.8 | 1.0142 \| 1.0664 \| 1.1300 | 33.43 \| 33.43 \| 28.54 | 1.5640 \| 1.5640 \| 1.5403 | +5.1% | -5.6% | +11.4% |
| Two-stage rocket | 1.2 | 1.0695 \| 1.2945 \| 1.7934 | 35.00 \| 48.14 \| 48.72 | 1.5824 \| 1.6006 \| 1.5892 | +21.0% | -27.8% | +67.7% |
| Two-stage rocket | 2 | 0.9115 \| 1.1008 \| 1.6475 | 11.36 \| 22.28 \| 25.63 | 1.3977 \| 1.5136 \| 1.5038 | +20.8% | -33.2% | +80.7% |
| Two-stage rocket | 3 | 0.8024 \| 0.9529 \| 1.5127 | 7.73 \| 15.47 \| 17.74 | 1.2733 \| 1.3550 \| 1.4116 | +18.8% | -37.0% | +88.5% |
| Two-stage rocket | 4 | 0.7325 \| 0.8700 \| 1.4207 | 6.19 \| 12.21 \| 13.99 | 1.1756 \| 1.2687 \| 1.3479 | +18.8% | -38.8% | +94.0% |

## What this revision changed

Mean over the six rockets of Bowshock relative to RASAero II (and to OpenRocket, whose harness now runs to Mach 4), **before → after**, RASAero II re-run with the equal-area guides on both sides (signed mean, with the mean of the absolute values in brackets; CP in calibers, Bowshock minus the other program):

| quantity | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| Cd off vs RASAero (%) | -31.0 → -24.4 (mean abs 31.0 → 24.4) | -11.8 → -11.9 (mean abs 14.2 → 14.0) | -24.4 → -22.9 (mean abs 24.4 → 22.9) | -31.1 → -27.4 (mean abs 31.1 → 27.4) | -33.7 → -30.7 (mean abs 33.7 → 30.7) | -35.4 → -33.2 (mean abs 35.4 → 33.2) |
| Cd off vs OpenRocket (%) | -6.0 → +3.0 (mean abs 6.0 → 3.2) | -2.6 → -2.8 (mean abs 3.8 → 6.2) | +9.2 → +11.3 (mean abs 10.9 → 12.2) | +7.3 → +12.9 (mean abs 8.7 → 13.3) | +8.5 → +13.3 (mean abs 9.6 → 13.7) | +11.5 → +15.1 (mean abs 12.3 → 15.7) |
| CNa(a=0) vs RASAero CNa(0-4) (%) | +1.0 → +1.0 (mean abs 1.0 → 1.0) | +8.1 → +8.1 (mean abs 8.1 → 8.1) | -8.5 → +8.0 (mean abs 10.1 → 8.9) | -5.7 → -3.6 (mean abs 8.7 → 9.4) | -16.7 → -2.4 (mean abs 16.7 → 7.5) | -21.1 → -4.1 (mean abs 21.1 → 7.4) |
| CNa(a=4deg) vs RASAero CNa(0-4) (%) | +14.3 → +12.2 (mean abs 14.3 → 12.2) | +21.4 → +19.4 (mean abs 21.4 → 19.4) | +0.7 → +16.0 (mean abs 6.2 → 16.0) | +5.6 → +6.0 (mean abs 9.5 → 8.6) | -1.3 → +8.2 (mean abs 8.2 → 11.4) | -1.9 → +6.5 (mean abs 9.2 → 9.3) |
| CNa(a=0) vs OpenRocket (%) | -0.0 → -0.0 (mean abs 0.0 → 0.0) | +0.0 → +0.0 (mean abs 0.0 → 0.0) | +23.3 → +45.4 (mean abs 23.3 → 45.4) | +80.1 → +84.4 (mean abs 80.1 → 84.4) | +71.2 → +100.5 (mean abs 71.2 → 100.5) | +64.4 → +99.5 (mean abs 64.4 → 99.5) |
| CP vs RASAero (cal) | +0.02 → +0.02 (mean abs 0.02 → 0.02) | +0.22 → +0.22 (mean abs 0.22 → 0.22) | +0.19 → +0.23 (mean abs 0.19 → 0.29) | +0.47 → +0.31 (mean abs 0.47 → 0.32) | +0.51 → -0.41 (mean abs 0.51 → 0.44) | +0.57 → -0.58 (mean abs 0.57 → 0.58) |
| CP vs OpenRocket (cal) | +0.00 → +0.00 (mean abs 0.00 → 0.00) | +0.00 → +0.00 (mean abs 0.00 → 0.00) | +0.38 → +0.42 (mean abs 0.38 → 0.42) | +1.59 → +1.43 (mean abs 1.59 → 1.43) | +2.16 → +1.24 (mean abs 2.16 → 1.24) | +2.52 → +1.38 (mean abs 2.52 → 1.38) |

(CNα at 4° is Bowshock's `stability(M, Re, 4°)`, the one that includes the crossflow body lift, against RASAero II's `CNalpha (0 to 4 deg)`; at α = 0 Bowshock has no body lift, and RASAero II's value includes its viscous term above Mach 1.)
What the methods did, in the order of the work:

1. **Supersonic fin lift and CP: finite-span linear theory instead of the 2-D plate.** CNα at α = 0 against RASAero II's moves from -17 % / -21 % (Mach 3 / 4) to -4 % / -7 %, and at Mach 1.5 from +25 % to 0 on the simple rocket (the 2-D plate had no tip loss).
   The theory was also compared directly with RASAero II's chart-based wing values on RASAero II's own (boundary-layer cut back) fin geometry: CLα within ±5 % on the simple, two-stage and subscale fins and ±9 % on the dual-parachute and Spaceport fins at Mach 1.2-4, fin centre of pressure within 0.03 root chords
   (`aero/wing_theory.rs`: Mach-box solution of the NACA TN 1860 / TN 2114 problem, checked against the Ackeret, Lagerstrom and slender-wing closed forms). With the fin lift alone the CP got **worse** at Mach 3-4 (+0.5 → +0.9 and +0.6 → +1.1 cal on average): the fin lift was larger and further aft, while the nose normal force stayed at the Mach-independent slender-body 2; step 2b below adds the nose's lift on the cylinder behind it (Syvertson and Dennis) and fades the fin's body carry-over with Mach number, which brings the CP back to the data
   (The same pattern is in the Arcas data, below.)
2. **Nose pressure drag: exact Taylor-Maccoll cone and second-order shock-expansion ogive.** The simple rocket's nose term at Mach 1.2 / 1.5 / 2 / 3 / 4 is 0.152 / 0.088 / 0.068 / 0.054 / 0.048 before and 0.070 / 0.065 / 0.061 / 0.055 / 0.052 after, RASAero II's 0.070 / 0.064 / 0.059 / 0.056 / 0.054;
   the conical nose 0.152 / 0.088 / 0.068 / 0.054 / 0.048 → 0.086 / 0.071 / 0.060 / 0.050 / 0.045 against 0.084 / 0.071 / 0.060 / 0.050 / 0.046. (Before, an ogive had the drag of the cone of the same length and base, 2.2 times RASAero II's at Mach 1.2.) The other four rockets agree with RASAero II's nose to ±0.008 at every Mach number.
3. **Fin drag: friction on the fin's own chord.** Fin friction uses the mean-chord Reynolds number and the roughness limit on the chord (Hoerner), a blunt trailing edge carries Hoerner's (subsonic) and Love's (supersonic, NACA TN 3819) base pressure, and sections with a round nose get Ackeret wave drag.
   The fin terms rise by 3 % (Mach 4) to 50 % (the subscale fins at Mach 1.2), the largest part being the friction (1.5-2.5 times), which also lifts the subsonic Cd (Mach 0.3: -31 % → -24 % against RASAero II, and from -6 % to +3 % against OpenRocket, which evaluates every component's friction at the rocket's length). No friction on the buried fin root was added: no published source supports it (Hoerner's junction drag is negative below t/c of about 8 %).
4. **Body crossflow lift from Jorgensen's crossflow drag coefficient.** At 4 degrees the viscous body lift now depends on the crossflow Mach and Reynolds number (Jorgensen NASA TN D-7228 / TR R-474) and no longer on a constant 1.1: at Mach 3 the viscous increment of the Spaceport final falls from 3.05 to 0.88 per radian (RASAero II 1.07) and the CP shift at 4° from -4.9 in to -1.2 in (RASAero II -1.8 in);
   the 25 mm model rockets have a subcritical crossflow Reynolds number and keep about 1.6 per radian where RASAero II has 0.2-0.5 (it assumes a supercritical coefficient).
5. **The exporter** writes the equal-area pair (see Method). RASAero II's Cd of the simple rocket at Mach 0.3 goes from 1.187 to 0.961, its Spaceport final from 0.863 to 0.825, and Bowshock's gap to it, together with the fin-friction change of 3, from -51 % to -34 % and from -30 % to -19 % on those rockets (the guides are still the biggest term, below).

Against published data (the Arcas sounding rocket, NASA TN D-4014, and the Basic Finner, DREV-TM-9703; `crates/bowshock-sim/tests/validation_arcas_anf.rs` runs them, and `nose_validation.rs` the nose data; mean |error| before → after):

| data | before | after |
|---|---|---|
| Arcas `CN_alpha`, fins on (6 Mach numbers, 4° secant) | 11.0 % | 11.7 % (bias -3 % → +12 %) |
| Arcas `CN_alpha`, fins off | 22.7 % | 11.1 % |
| Arcas `x_cp` short / long model | 1.2 % / 1.1 % | 2.8 % / 3.6 % |
| Arcas fin axial force on - off | 48 % | 31 % |
| Basic Finner `CN_alpha`, wind tunnel / free flight, Mach ≥ 1.05 | 13.7 % / 20.1 % | 2.3 % / 4.8 % |
| Basic Finner `x_cp`, wind tunnel / free flight | 2.2 % / 2.5 % | 1.7 % / 2.3 % |
| Basic Finner `C_D0` (double-wedge fins, no trailing-edge base; with the base drag of the real 0.08-caliber trailing edge added by hand, the test prints -9.6 .. +11.7 %) | 17.2 % | 17.9 % |
| NASA SP-3004 exact cone `Cp` (138 cells) | mean 15 %, worst +90 % | within 3e-5 + 2e-4 Cp |
| Stoney TR R-100 nose drag, cone / K = 1 parabola, Mach ≥ 1.2 (mean abs `Cd`) | 0.021 / 0.030 | 0.0024 / 0.0037 |

## Differences, and why

1. **Cd: RASAero II is 8-43 % above Bowshock on five of the six rockets and 30-120 % above OpenRocket. The launch guides, the fin edges and the bare body account for it.** The same rocket with the guides
   removed, then the fins made 0.1 mm thick, then the fins removed (`compare_rasaero`, Cd power-off at Mach 0.3 / 0.8 / 1.2 / 2.0 / 3.0 / 4.0, RASAero II | Bowshock):

   *Simple rocket* (3 rounded fins 2 mm, 1 lug 7 × 35 mm on a 25 mm body; the lug is written as the equal-area pair):

   | variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
   |---|---|---|---|---|---|---|
   | the rocket | 0.9614 \| 0.6358 (-33.9%) | 0.9642 \| 0.7285 (-24.4%) | 1.3773 \| 0.9490 (-31.1%) | 1.1531 \| 0.7399 (-35.8%) | 0.9960 \| 0.6085 (-38.9%) | 0.9196 \| 0.5302 (-42.3%) |
   | halflug | 0.9614 \| 0.6295 (-34.5%) | 0.9642 \| 0.7223 (-25.1%) | 1.3773 \| 0.9429 (-31.5%) | 1.1531 \| 0.7338 (-36.4%) | 0.9960 \| 0.6024 (-39.5%) | 0.9196 \| 0.5241 (-43.0%) |
   | nolugs | 0.7360 \| 0.6033 (-18.0%) | 0.7388 \| 0.6924 (-6.3%) | 1.0456 \| 0.9090 (-13.1%) | 0.8133 \| 0.6973 (-14.3%) | 0.6562 \| 0.5651 (-13.9%) | 0.5810 \| 0.4866 (-16.2%) |
   | thinfins | 0.3612 \| 0.5560 (+53.9%) | 0.3570 \| 0.6060 (+69.8%) | 0.5430 \| 0.6317 (+16.3%) | 0.3957 \| 0.4466 (+12.9%) | 0.2881 \| 0.3143 (+9.1%) | 0.2324 \| 0.2374 (+2.2%) |
   | bare | 0.3414 \| 0.4202 (+23.1%) | 0.3369 \| 0.4757 (+41.2%) | 0.5185 \| 0.5097 (-1.7%) | 0.3760 \| 0.3548 (-5.6%) | 0.2700 \| 0.2495 (-7.6%) | 0.2150 \| 0.1895 (-11.9%) |
   | bare, smooth surface, laminar to turbulent | 0.2586 \| 0.3116 (+20.5%) | 0.2492 \| 0.3627 (+45.5%) | 0.4317 \| 0.4393 (+1.8%) | 0.3188 \| 0.3330 (+4.5%) | 0.2361 \| 0.2725 (+15.4%) | 0.1857 \| 0.2373 (+27.8%) |

   *Dual parachute* (3 square fins 2.4 mm, 2 rail guides on a 57 mm body):

   | variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
   |---|---|---|---|---|---|---|
   | the rocket | 1.1434 \| 0.8573 (-25.0%) | 1.0194 \| 0.9437 (-7.4%) | 1.3841 \| 1.0494 (-24.2%) | 1.1678 \| 0.8378 (-28.3%) | 1.0319 \| 0.6854 (-33.6%) | 0.9496 \| 0.5987 (-36.9%) |
   | halflug | 1.1434 \| 0.8573 (-25.0%) | 1.0194 \| 0.9437 (-7.4%) | 1.3841 \| 1.0494 (-24.2%) | 1.1678 \| 0.8378 (-28.3%) | 1.0319 \| 0.6854 (-33.6%) | 0.9496 \| 0.5987 (-36.9%) |
   | nolugs | 0.9462 \| 0.8059 (-14.8%) | 0.7673 \| 0.8651 (+12.7%) | 1.0993 \| 0.9208 (-16.2%) | 0.9577 \| 0.7256 (-24.2%) | 0.8219 \| 0.5739 (-30.2%) | 0.7396 \| 0.4861 (-34.3%) |
   | thinfins | 0.4376 \| 0.6357 (+45.3%) | 0.4281 \| 0.6803 (+58.9%) | 0.5902 \| 0.6610 (+12.0%) | 0.4311 \| 0.4676 (+8.5%) | 0.3105 \| 0.3230 (+4.0%) | 0.2470 \| 0.2393 (-3.1%) |
   | bare | 0.4246 \| 0.4968 (+17.0%) | 0.4190 \| 0.5480 (+30.8%) | 0.5728 \| 0.5439 (-5.0%) | 0.4112 \| 0.3789 (-7.9%) | 0.2904 \| 0.2611 (-10.1%) | 0.2272 \| 0.1941 (-14.6%) |
   | bare, smooth surface, laminar to turbulent | 0.3483 \| 0.4000 (+14.8%) | 0.3183 \| 0.4283 (+34.6%) | 0.4763 \| 0.4760 (-0.1%) | 0.3459 \| 0.3696 (+6.9%) | 0.2513 \| 0.3066 (+22.0%) | 0.1928 \| 0.2680 (+39.0%) |

   * *Launch guides.* RASAero II models two lugs and two rail guides whatever the file holds (manual p. 19 and 21), and charges a lug by its frontal area and a guide by its diameter times height, independent of the lug's length and bore (the same rocket with the lug half as long gives the same Cd to four digits at every Mach number). With the equal-area pair
     the single 7 mm lug of the simple rocket costs 0.225 of Cd in RASAero II at Mach 0.3 and 0.8 (0.451 before the exporter fix) and 0.340 at Mach 2, against 0.033 and 0.043 in Bowshock; the dual-parachute rocket's two rail guides cost 0.197 (Mach 0.3) and 0.210 (Mach 2) against 0.051 and 0.112
     (OpenRocket's whole-rocket Cd of the simple rocket is 0.634). What is left is a model difference, an order of magnitude in the lug and a factor of 2-4 in the rail guides; neither program resolves the guide in the boundary layer, and no published drag of a rocket guide exists to decide
     (`ROADMAP.md`, *Open questions: aerodynamics*).
   * *Fin edges, thickness and friction.* The thin-fin and thick-fin rows differ by 0.375 (simple, 3 × 1.18 in × 0.079 in fins) and 0.509 (dual parachute) in RASAero II at Mach 0.3, against 0.047 and 0.170 in Bowshock; at Mach 2 by 0.418 and 0.527 against 0.251 and 0.258.
     RASAero II's thickness drag is about the frontal area of the fin edges at every Mach number (a blunt edge's stagnation or round-nose drag plus a trailing-edge base), Bowshock's is a fraction of it subsonically and 60 % of it at Mach 2; the trailing-edge base is now Hoerner's (ch. III, `C_DB = 0.135 / C_fB^(1/3)` on the base area)
     subsonically and Love's two-dimensional turbulent base pressure (NACA TN 3819) supersonically, and the leading edge is evaluated at the Mach number normal to it. In the other direction, Bowshock's drag of the 0.1 mm fins (flat-plate friction of each fin on its own chord with the roughness limit, Hoerner and Schlichting) is now 0.556 against
     RASAero II's 0.361 at Mach 0.3: RASAero II's value is only 0.020 above the bare body, far below the friction of three 1.2 in fins, so for a thin round or square fin it is not a flat-plate friction. (Bowshock's friction was the rocket's, at 2-3 times the chord's Reynolds number and 8-50 times its length, before this revision.)
     The subscale rocket has no guides and NACA fins 3 mm thick and is where the three programs agree best: Bowshock is -6 % (Mach 0.3) and +7 % (Mach 0.8) from RASAero II, whose Cd is +6 % and -12 % from OpenRocket's.
     (The Spaceport final's remaining -19 % to -25 % is its rail guides, one per 6.17 in stage, which RASAero II models as two: the exporter now writes the equal-area pair, 0.439 × 0.484 in instead of 0.621 × 0.685 in.)
   * *Bare body.* With neither, Bowshock is 17-23 % above RASAero II at Mach 0.3 and 31-41 % at Mach 0.8, about equal at Mach 1.2 (-5 % .. -2 %), and **below** by 6-8 % at Mach 2, 8-10 % at Mach 3 and 12-15 % at Mach 4 (simple | dual). Not roughness or
     transition at low speed: on RASAero II's default smooth surface with laminar-to-turbulent flow (`Aero::perfect_finish`, zero roughness) the same bare bodies read +14.8 % .. +20.5 % at Mach 0.3 and +4.5 % .. +6.9 % at Mach 2. Bowshock's subsonic body drag is friction (0.289 on the simple body) plus a base term of 0.132 that grows to
     0.203 at Mach 0.8, the base law of Fleeman and Niskanen (OpenRocket's is the same); RASAero II's total is flat to Mach 0.8 and its base term, 0.05 on both bodies at Mach 0.3 (the base drag of a body with a thicker boundary layer is smaller, Hoerner ch. III), is 2.4 times lower.
     Above Mach 1 the base terms agree within -3 .. +15 % (Bowshock's `0.25/M` against the turbulent base-pressure curves of Love, NACA TN 3819), and the friction gap at Mach 3-4 comes from the roughness model: Bowshock's `1/(1 + 0.18 M^2)` factor on the roughness limit removes the roughness effect as the Mach number rises
     (rough/smooth 1.50 at Mach 1.2, 1.07 at Mach 4), RASAero II keeps about +40 % of it; which is closer to flight is an open question (`ROADMAP.md`).
2. **The nose, with RASAero II as the third opinion: all three differ only through OpenRocket.** OpenRocket's code gives a tangent ogive almost no wave drag (0.0004 of Cd at Mach 2 against Bowshock's 0.061), so changing the simple rocket's nose to a cone changes OpenRocket's Cd by **+11.6 % at Mach 1.2 and +8.7 % at Mach 2**, Bowshock's by +0.5 % and -1.1 %
   and RASAero II's by +0.2 % and -0.6 %. Bowshock's ogive used to carry the drag of the cone of the same length; it is now computed from the exact Taylor-Maccoll cone (Taylor and Maccoll 1933; NACA Rep. 1135; Sims, NASA SP-3004) and the second-order shock-expansion method for the ogive (Syvertson and Dennis, NACA Rep. 1328),
   with Stoney's free-flight data (NASA TR R-100) in the transonic range, and agrees with RASAero II's nose term to ±0.008 of Cd at Mach 1.2-4 on all six rockets (this revision, section above).
3. **CNα and CP.** At Mach 0.3 Bowshock's CNα is within +0.6 .. +1.9 % of RASAero II's and the CP within 0.02 cal on all six rockets (OpenRocket the same). Subsonically both keep the Barrowman value to Mach 0.9 (Bowshock's Prandtl-Glauert growth of the fin lift
   gives +5 .. +9 % and +0.19 .. +0.26 cal at Mach 0.8, +17 % on the two-stage; this is Niskanen's transonic CP drift, kept below Mach 0.9). Above Mach 1 the fin lift is the finite-span linear theory of the planform (Malvestuto, Margolis and Ribner NACA TN 1860; Harmon and Jeffreys TN 2114; DATCOM 4.1.3.2), with the slender-body
   wing-body interference `(1 + r/(r + s))^2` (Pitts, Nielsen and Kaattari, NACA Rep. 1307) and the fin CP from its chordwise loading. Bowshock's CNα (α = 0) against RASAero II's `CNalpha (0 to 4 deg)`, mean over the six rockets: +9 % at Mach 1.2 (-1 % .. +27 %), -0.2 % at Mach 2 (-8 % .. +17 %), -4 % and -7 % at Mach 3 and 4
   (it was -17 % and -21 %), and against OpenRocket's 1.5-2 times: OpenRocket's supersonic fin slope is the one Bowshock used to have, OpenRocket and RASAero II differ by up to a factor 2.3 (Mach 2: 8.96 | 15.42 | 16.77 for OpenRocket | Bowshock | RASAero II, simple rocket; 11.36 | 23.85 | 25.63, two-stage).
   The transonic band is bridged by a quartic in the lift slope between Mach 0.9 and 1.05 (the first node of the lifting-surface table; linear and slender-body theory meet at Mach 1) and by a smootherstep in the CP: against RASAero II's Mach 0.95 / 1.0 / 1.05 values of the simple rocket (13.9 / 15.9 / 18.0 potential) Bowshock reads 13.4 / 15.2 / 17.0.
   **Where Bowshock is still off.** After the body-lift work (below) the average CP is aft of RASAero II's by 0.2-0.3 cal at Mach 1.2-2 and **forward** of it by 0.4 / 0.6 cal at Mach 3 / 4 (the conservative direction; per rocket, worst case at Mach ≥ 1.2: -0.6 .. -0.8 cal on the four small rockets, +0.7 / +0.8 cal on the Spaceport final and subscale rocket).
   Against the Arcas data the CP is within 2.8 % (short model) and 3.6 % (long), so the residual against RASAero II is not Bowshock being too far aft: RASAero II's body lift grows with Mach number and fineness and its fins are cut back by the boundary layer (its effective fin is smaller than the drawn one, about 20 % in span on the subscale rocket, reconstructed from its output), which moves its CP in a direction the Arcas and Basic Finner data (which carry no such correction; Bowshock's fin lift is within +17 % and -9 % of them) do not call for. No published source defines the cut-back, so it is not modelled.
   **Body lift.** The nose's lift on the cylinder behind it is Syvertson and Dennis's (NACA Rep. 1328, eqs. C1-C5; Mach ≥ 1.5, faded in to 3 where the report's data begin), and the fin's body carry-over is faded with `β (r + s)/c_r` (an own fit to the Basic Finner and Arcas, marked as such in `docs/aero-references.md`; Rep. 1307 and Nielsen show the same trend but their charts could not be digitised here). The nose's own potential slope stays 2 per radian at every Mach number: no published method gives it a Mach dependence (Syvertson and Dennis 1.6-2.0, Jorgensen's potential term is the slender-body value); the rise in the Arcas fins-off data is the viscous crossflow term and the carry-over.
4. **Power-on drag.** RASAero II's nozzle credit (power-on minus power-off Cd, nozzle exit as Bowshock estimates it) is 0.0071 on the simple rocket at Mach 0.3, 0.0157 on the dual-parachute rocket and
   0.0020 on the two-stage; Bowshock's is 0.0171, 0.0380 and 0.0046, 2.3-2.4 times larger subsonically, and equal to within 20 % at Mach 2. RASAero II credits a tabulated base pressure coefficient (about 0.055 subsonically, 0.15 at Mach 1.2-2, from its output) times the exit area, Bowshock its own base coefficient (0.12 + 0.13 M^2); the ratio of the two
   coefficients is the factor, as for the bare body in item 1. It is a base-drag model difference, not an input error.
5. **Reynolds number** is not a source of any difference: it agrees to 0.00 % (Method).

Not compared: the rockets with pods and the tube-fin rocket (RASAero II has neither); angles of attack other than zero and four degrees; Mach numbers above 4 (RASAero II goes to 25; Bowshock's table
stops at 8); flights (RASAero II's flight simulation needs its own motor database; the apogee agreement of Bowshock's flights with RASAero II's own is in the CFD validation notes
for six flown rockets).

## Where RASAero II's numbers come from, in the published literature

RASAero II is calibrated, in its authors' words, "against NACA and NASA wind tunnel model, free-flight model and sounding rocket data" (Rogers and Cooper, *RASAero II Users Manual*; the data sets listed on rasaero.com/dl_aerodynamics.htm are James and Carros, NACA RM A53D02; Ferris, NASA TN D-4013; Babb and Fuller, NASA TN D-4014; Stoney, NASA TR R-100; the Aerobee 150A report).
Its output over Mach 1.05-25 is reproduced to 7 digits by an out-of-tree re-implementation (not part of the repository), whose structure is a sum of terms, each a published theory with a fitted curve; the table says which, for the terms this document compares, and where Bowshock now stands.

| term | published method behind it | Bowshock | remaining gap |
|---|---|---|---|
| nose wave drag, cone | exact Taylor-Maccoll cone (Taylor and Maccoll 1933; Kopal 1947; NACA Rep. 1135) | the same, solved exactly (Sims, SP-3004 as test) | none (0.2-2.6 % in the exact cone) |
| nose wave drag, ogive | second-order shock-expansion (Syvertson and Dennis, NACA TN 3527 / Rep. 1328); Stoney TR R-100 | the same method and data | ±0.008 of Cd |
| body base drag | turbulent base pressure of bodies of revolution (Love, NACA TN 3819; Stoney R-100) | Fleeman `0.25/M` | -3 .. +15 % |
| skin friction | Prandtl-Schlichting turbulent flat plate with compressibility; roughness limit of the rough plate (Schlichting; Hoerner ch. 2) | Schlichting/Hoerner with the `1/(1 + 0.18 M^2)` roughness factor | 5-8 % at Mach 1.2-2 rising to 20-28 % at Mach 4-5 (open question) |
| fin lift | 3-D linear supersonic wing theory (Malvestuto, Margolis and Ribner NACA TN 1860 / Rep. 1041; Harmon and Jeffreys TN 2114; DATCOM) | the same problem solved by the Mach-box method for the planform | ±4 % in CLα, 0.03 chord in CP on the same geometry |
| body-fin interference | slender-body wing-body theory (Spreiter NACA Rep. 962; Pitts, Nielsen and Kaattari NACA Rep. 1307) | `(1 + tau)^2`, `K_W(B)` on the fin | none in the total; RASAero II's cut-back fin is smaller |
| nose and body normal force | slender-body theory with the nose-body charts of NACA Rep. 1307 / DATCOM Sec. 4.2 | slender-body 2, Mach independent | 0.2-1.3 in CNα, 0.5-1 cal in CP at Mach 3-4 |
| viscous crossflow lift | Allen and Perkins crossflow analogy with Jorgensen's `Cd_n(M_n, Re_n)` (NASA TN D-7228, TR R-474) | the same, digitised from R-474 | the supercritical band of RASAero II against Bowshock's subcritical 25 mm bodies |
| fin wave drag | Ackeret linear theory (Ackeret 1925; Liepmann and Roshko; Hilton 1951) | Ackeret for sharp and NACA-type sections, none for plates | blunt-edge sections (Hoerner) |
| fin leading edge and trailing edge | cylinder in crossflow at the normal Mach number (Hoerner ch. III and XVI); blunt-trailing-edge base pressure (Hoerner III, Love TN 3819) | the same; Square keeps its stagnation edge | RASAero II doubles a square edge (no published source found) |
| fin friction | flat plate on the chord's Reynolds number (Hoerner) | the same | RASAero II adds the buried root as "fin interference"; no published source found (Hoerner's junction drag is negative for thin fins), not included |
| launch lug and rail guide | none: no published drag of a rocket guide was found | Darcy-Weisbach lug and Gowen-Perkins cylinder in the boundary layer | an order of magnitude (open question) |

## The RASAero II file, and driving the program

`.CDX1` is XML in inches (the sample `AeroPac104KStageOne&Two-2.CDX1` of RASAero II's own folder, and files it saved, give every element name and string; the unit tests of `cdx1` pin the
element structure of that example). Two things worth knowing about the program: it keeps a file open after failing to read it (a second try of the same name reports a sharing violation, so a
bad file needs a new name), and the power-on drag needs a simulation (a motor of its own database) in the file even for Aero Plots.
The exporter writes the launch lug and rail guide of a tube as the equal-area pair (Method); with it the single 7 mm lug of the simple rocket costs 0.225 of Cd in RASAero II, as two lugs of the same total frontal area do, where one lug written with its own dimensions cost 0.451 (RASAero II charges two).
Driving it for the comparison: `tools/compare-rasaero/drive.sh` opens each file (File > Open), clicks *Aero Plots* (and *Sustainer+Booster* for a staged rocket), and writes the CSV
(File > Export > To CSV File); it checks that RASAero II is the front application before every click and stops otherwise.
