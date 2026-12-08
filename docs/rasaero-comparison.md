# Bowshock vs RASAero II

How do Bowshock's aerodynamics compare to RASAero II's on the same rockets? Measured with RASAero II 1.0.2.0 (Rogers Aeroscience, run under CrossOver), the
exporter `bowshock_model::cdx1` (the Analyze **Export > RASAero .CDX1** button writes the same file) and the `compare_rasaero` example of `bowshock-sim`.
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
  overrides, a finish with no roughness of its own, and RASAero II's two rail guides or lugs where the rocket has another number. The six rockets compared carry
  only two such notes: *Regular paint, 60 µm, is written as Rough Camouflage Paint, 30.5 µm* (all six), and one rail guide per stage on the Spaceport final and one launch lug on the
  simple rockets, where RASAero II always models two.
* **Same conditions.** ISA sea level, alpha 0, Mach 0.1-2.0 in steps of 0.01 (RASAero II's own grid). **Reynolds number:** RASAero II's CSV carries its Reynolds number
  per Mach number; it is ISA sea level and the length of the rocket (the whole vehicle for the *Sustainer+Booster* table of a staged rocket), and equals `Mach a L / ν` of Bowshock's
  atmosphere to 0.00 % on all six rockets, so Bowshock is run on RASAero II's column. **Flow and finish:** RASAero II's `Turbulence` True (fully turbulent skin friction) and the
  roughness of the surface it was told, 30.5 µm; Bowshock's default is fully turbulent, and its roughness is set to the same 30.5 µm on every surface. (RASAero II's default,
  smooth with laminar-to-turbulent transition, is run for the bare-body variants below.) **Reference area:** the largest cross-section in both. **Staged rockets:** RASAero II's
  *Sustainer+Booster*. **Power-on:** the nozzle exit diameter Bowshock's drag uses for each stage's motor is written to RASAero II's simulation (with a placeholder motor of its
  own database, harness only: the app's export leaves the simulation list empty, the motors are chosen in RASAero II).
* **Quantities.** `CD Power-Off` and `CD Power-On`; CNα: RASAero II's `CNalpha (0 to 4 deg)`, which is the linear Barrowman slope below Mach 1 (its CN is linear in alpha;
  the Rogers viscous term is off), against Bowshock's slope at alpha 0; CP in inches from the nose tip against Bowshock's CP at alpha 0.
* Differences are Bowshock relative to RASAero II. "cal" is calibers of the reference diameter.

## Results

Worst case over the sweep (Mach 0.1-2.0; the transonic band, 0.8-1.2, is in "all" but in neither column):

| rocket | worst Cd power-off Δ (all) | Mach ≤ 0.8 | Mach ≥ 1.2 | mean \|Cd Δ\| | worst Cd power-on Δ | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 |
|---|---|---|---|---|---|---|---|
| A simple model rocket | -52.4% | -52.4% | -51.9% | 46.2 % | -53.4% | +6.4% / +27.5% | +0.202 / +0.681 |
| simple rocket, conical nose | -52.2% | -52.0% | -52.2% | 46.3 % | -53.0% | +6.4% / +29.3% | +0.194 / +0.532 |
| Dual parachute deployment | -34.0% | -34.0% | -31.2% | 24.5 % | -36.1% | +4.8% / +17.9% | +0.219 / +0.779 |
| Two-stage rocket | -39.8% | -39.8% | -37.4% | 29.1 % | -40.0% | +17.2% / -20.0% | +0.233 / +0.141 |
| **Spaceport final** (user) | -31.6% | -31.6% | -27.9% | 25.7 % | -34.0% | +5.0% / +47.4% | +0.212 / +0.758 |
| **Spaceport subscale Rev 4** (user) | +28.0% | -17.0% | -17.6% | 13.2 % | +26.2% | +8.9% / +10.3% | +0.260 / +0.871 |

Static aerodynamics, alpha 0 (the rockets above; Cd on the reference area; CP in inches from the nose tip; the full tables, with Bowshock's drag by source, are in
`docs/rasaero-comparison-tables.md`):

| rocket | Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | CP RAS (in) | CP BS (in) | ΔCP (cal) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A simple model rocket | 0.3 | 1.1868 | 0.5811 | -51.0% | 1.1797 | 0.5640 | -52.2% | 11.876 | 11.970 | +0.8% | 12.57 | 12.59 | +0.016 |
| A simple model rocket | 0.8 | 1.1896 | 0.7635 | -35.8% | 1.1794 | 0.7372 | -37.5% | 11.876 | 12.636 | +6.4% | 12.57 | 12.77 | +0.202 |
| A simple model rocket | 1.2 | 1.7090 | 0.9429 | -44.8% | 1.6898 | 0.9159 | -45.8% | 19.215 | 17.594 | -8.4% | 13.27 | 13.50 | +0.235 |
| A simple model rocket | 2 | 1.4929 | 0.7180 | -51.9% | 1.4736 | 0.7018 | -52.4% | 16.769 | 15.918 | -5.1% | 13.07 | 13.47 | +0.401 |
| simple rocket, conical nose | 0.3 | 1.1749 | 0.5801 | -50.6% | 1.1678 | 0.5630 | -51.8% | 11.876 | 11.970 | +0.8% | 12.71 | 12.72 | +0.016 |
| simple rocket, conical nose | 0.8 | 1.1780 | 0.7600 | -35.5% | 1.1677 | 0.7336 | -37.2% | 11.876 | 12.636 | +6.4% | 12.71 | 12.90 | +0.194 |
| simple rocket, conical nose | 1.2 | 1.7113 | 0.9322 | -45.5% | 1.6922 | 0.9052 | -46.5% | 18.951 | 17.594 | -7.2% | 13.48 | 13.59 | +0.114 |
| simple rocket, conical nose | 2 | 1.4857 | 0.7102 | -52.2% | 1.4664 | 0.6940 | -52.7% | 16.547 | 15.918 | -3.8% | 13.28 | 13.57 | +0.294 |
| Dual parachute deployment | 0.3 | 1.1434 | 0.7994 | -30.1% | 1.1277 | 0.7614 | -32.5% | 14.621 | 14.711 | +0.6% | 47.39 | 47.43 | +0.018 |
| Dual parachute deployment | 0.8 | 1.0194 | 0.9133 | -10.4% | 0.9966 | 0.8548 | -14.2% | 14.621 | 15.327 | +4.8% | 47.39 | 47.88 | +0.219 |
| Dual parachute deployment | 1.2 | 1.3841 | 1.0585 | -23.5% | 1.3415 | 0.9985 | -25.6% | 23.026 | 20.561 | -10.7% | 49.41 | 49.90 | +0.216 |
| Dual parachute deployment | 2 | 1.1678 | 0.8035 | -31.2% | 1.1249 | 0.7675 | -31.8% | 19.582 | 18.063 | -7.8% | 48.36 | 49.53 | +0.524 |
| Two-stage rocket | 0.3 | 1.3557 | 0.8727 | -35.6% | 1.3537 | 0.8681 | -35.9% | 28.536 | 29.064 | +1.9% | 60.64 | 60.72 | +0.020 |
| Two-stage rocket | 0.8 | 1.1300 | 1.0320 | -8.7% | 1.1272 | 1.0249 | -9.1% | 28.536 | 33.435 | +17.2% | 60.64 | 61.57 | +0.233 |
| Two-stage rocket | 1.2 | 1.7934 | 1.2512 | -30.2% | 1.7882 | 1.2439 | -30.4% | 48.725 | 38.979 | -20.0% | 62.57 | 62.56 | -0.001 |
| Two-stage rocket | 2 | 1.6475 | 1.0316 | -37.4% | 1.6423 | 1.0272 | -37.5% | 25.632 | 20.729 | -19.1% | 59.20 | 59.77 | +0.141 |
| **Spaceport final** (user) | 0.3 | 0.8628 | 0.6019 | -30.2% | 0.8491 | 0.5689 | -33.0% | 18.506 | 18.626 | +0.6% | 138.41 | 138.54 | +0.020 |
| **Spaceport final** (user) | 0.8 | 0.9460 | 0.7385 | -21.9% | 0.9262 | 0.6877 | -25.8% | 18.506 | 19.441 | +5.0% | 138.41 | 139.72 | +0.212 |
| **Spaceport final** (user) | 1.2 | 1.1087 | 0.8793 | -20.7% | 1.0717 | 0.8271 | -22.8% | 25.761 | 27.036 | +4.9% | 141.38 | 143.53 | +0.349 |
| **Spaceport final** (user) | 2 | 0.8985 | 0.6476 | -27.9% | 0.8613 | 0.6163 | -28.4% | 22.342 | 24.352 | +9.0% | 137.83 | 141.80 | +0.643 |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.7226 | 0.6178 | -14.5% | 0.7157 | 0.6012 | -16.0% | 16.750 | 16.928 | +1.1% | 67.14 | 67.22 | +0.027 |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.7559 | 0.8104 | +7.2% | 0.7459 | 0.7849 | +5.2% | 16.750 | 18.236 | +8.9% | 67.14 | 67.92 | +0.260 |
| **Spaceport subscale Rev 4** (user) | 1.2 | 1.1373 | 0.9969 | -12.3% | 1.1187 | 0.9708 | -13.2% | 24.587 | 22.246 | -9.5% | 68.97 | 69.72 | +0.249 |
| **Spaceport subscale Rev 4** (user) | 2 | 0.9429 | 0.7767 | -17.6% | 0.9242 | 0.7610 | -17.7% | 17.585 | 16.239 | -7.7% | 65.37 | 67.81 | +0.815 |

Three-way, alpha 0, power-off (OpenRocket 23.09's numbers from `docs/openrocket-comparison.md`'s harness, first flown configuration; CP in metres from the nose tip):

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| Dual parachute deployment | 0.3 | 0.8148 \| 0.7994 \| 1.1434 | 14.71 \| 14.71 \| 14.62 | 1.2047 \| 1.2047 \| 1.2037 | -1.9% | -30.1% | +40.3% |
| Dual parachute deployment | 0.8 | 0.8969 \| 0.9133 \| 1.0194 | 15.33 \| 15.33 \| 14.62 | 1.2161 \| 1.2161 \| 1.2037 | +1.8% | -10.4% | +13.7% |
| Dual parachute deployment | 1.2 | 0.9030 \| 1.0585 \| 1.3841 | 16.23 \| 20.56 \| 23.03 | 1.2347 \| 1.2674 \| 1.2551 | +17.2% | -23.5% | +53.3% |
| Dual parachute deployment | 2 | 0.7008 \| 0.8035 \| 1.1678 | 10.03 \| 18.06 \| 19.58 | 1.1457 \| 1.2580 \| 1.2283 | +14.7% | -31.2% | +66.6% |
| simple rocket, conical nose | 0.3 | 0.6302 \| 0.5801 \| 1.1749 | 11.97 \| 11.97 \| 11.88 | 0.3231 \| 0.3232 \| 0.3227 | -8.0% | -50.6% | +86.4% |
| simple rocket, conical nose | 0.8 | 0.8091 \| 0.7600 \| 1.1780 | 12.64 \| 12.64 \| 11.88 | 0.3276 \| 0.3276 \| 0.3227 | -6.1% | -35.5% | +45.6% |
| simple rocket, conical nose | 1.2 | 0.9823 \| 0.9322 \| 1.7113 | 13.87 \| 17.59 \| 18.95 | 0.3357 \| 0.3452 \| 0.3424 | -5.1% | -45.5% | +74.2% |
| simple rocket, conical nose | 2 | 0.7412 \| 0.7102 \| 1.4857 | 8.96 \| 15.92 \| 16.55 | 0.3136 \| 0.3446 \| 0.3372 | -4.2% | -52.2% | +100.4% |
| A simple model rocket | 0.3 | 0.6339 \| 0.5811 \| 1.1868 | 11.97 \| 11.97 \| 11.88 | 0.3198 \| 0.3198 \| 0.3194 | -8.3% | -51.0% | +87.2% |
| A simple model rocket | 0.8 | 0.8046 \| 0.7635 \| 1.1896 | 12.64 \| 12.64 \| 11.88 | 0.3244 \| 0.3244 \| 0.3194 | -5.1% | -35.8% | +47.9% |
| A simple model rocket | 1.2 | 0.8798 \| 0.9429 \| 1.7090 | 13.87 \| 17.59 \| 19.22 | 0.3327 \| 0.3429 \| 0.3371 | +7.2% | -44.8% | +94.3% |
| A simple model rocket | 2 | 0.6821 \| 0.7180 \| 1.4929 | 8.96 \| 15.92 \| 16.77 | 0.3090 \| 0.3420 \| 0.3320 | +5.3% | -51.9% | +118.9% |
| **Spaceport final** (user) | 0.3 | 0.6377 \| 0.6019 \| 0.8628 | 18.63 \| 18.63 \| 18.51 | 3.5186 \| 3.5188 \| 3.5157 | -5.6% | -30.2% | +35.3% |
| **Spaceport final** (user) | 0.8 | 0.7549 \| 0.7385 \| 0.9460 | 19.44 \| 19.44 \| 18.51 | 3.5487 \| 3.5489 \| 3.5157 | -2.2% | -21.9% | +25.3% |
| **Spaceport final** (user) | 1.2 | 0.7838 \| 0.8793 \| 1.1087 | 21.00 \| 27.04 \| 25.76 | 3.5822 \| 3.6457 \| 3.5910 | +12.2% | -20.7% | +41.5% |
| **Spaceport final** (user) | 2 | 0.5849 \| 0.6476 \| 0.8985 | 13.18 \| 24.35 \| 22.34 | 3.3577 \| 3.6016 \| 3.5008 | +10.7% | -27.9% | +53.6% |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.6842 \| 0.6178 \| 0.7226 | 16.93 \| 16.93 \| 16.75 | 1.7074 \| 1.7075 \| 1.7054 | -9.7% | -14.5% | +5.6% |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.8625 \| 0.8104 \| 0.7559 | 18.24 \| 18.24 \| 16.75 | 1.7252 \| 1.7252 \| 1.7054 | -6.0% | +7.2% | -12.4% |
| **Spaceport subscale Rev 4** (user) | 1.2 | 0.9348 \| 0.9969 \| 1.1373 | 18.59 \| 22.25 \| 24.59 | 1.7372 \| 1.7708 \| 1.7518 | +6.6% | -12.3% | +21.7% |
| **Spaceport subscale Rev 4** (user) | 2 | 0.7472 \| 0.7767 \| 0.9429 | 9.12 \| 16.24 \| 17.59 | 1.5491 \| 1.7224 \| 1.6604 | +3.9% | -17.6% | +26.2% |
| Two-stage rocket | 0.3 | 0.8946 \| 0.8727 \| 1.3557 | 29.06 \| 29.06 \| 28.54 | 1.5423 \| 1.5423 \| 1.5403 | -2.5% | -35.6% | +51.5% |
| Two-stage rocket | 0.8 | 1.0142 \| 1.0320 \| 1.1300 | 33.43 \| 33.43 \| 28.54 | 1.5640 \| 1.5640 \| 1.5403 | +1.7% | -8.7% | +11.4% |
| Two-stage rocket | 1.2 | 1.0695 \| 1.2512 \| 1.7934 | 35.00 \| 38.98 \| 48.72 | 1.5824 \| 1.5891 \| 1.5892 | +17.0% | -30.2% | +67.7% |
| Two-stage rocket | 2 | 0.9115 \| 1.0316 \| 1.6475 | 11.36 \| 20.73 \| 25.63 | 1.3977 \| 1.5181 \| 1.5038 | +13.2% | -37.4% | +80.7% |

## Differences, and why

1. **Cd: on five of the six rockets RASAero II is 9-52 % above Bowshock and 14-119 % above OpenRocket. The excess is its launch guides and its fin thickness, with a smaller one in the bare body.** The same rocket with the guides
   removed, then the fins made 0.1 mm thick, then the fins removed (`compare_rasaero`, Cd power-off at Mach 0.3 / 0.8 / 1.2 / 2.0, RASAero II | Bowshock):

   | | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 |
   |---|---|---|---|---|
   | **simple rocket** (3 rounded fins 2 mm, 1 lug 7 × 35 mm on a 25 mm body) | 1.187 \| 0.581 | 1.190 \| 0.764 | 1.709 \| 0.943 | 1.493 \| 0.718 |
   | without the lug | 0.736 \| 0.549 | 0.739 \| 0.728 | 1.046 \| 0.903 | 0.813 \| 0.675 |
   | and 0.1 mm fins | 0.361 \| 0.511 | 0.357 \| 0.578 | 0.543 \| 0.675 | 0.396 \| 0.427 |
   | and no fins (bare body) | 0.341 \| 0.420 | 0.337 \| 0.486 | 0.519 \| 0.592 | 0.376 \| 0.362 |
   | **Dual parachute** (3 square fins 2.4 mm, 2 rail guides) | 1.143 \| 0.799 | 1.019 \| 0.913 | 1.384 \| 1.059 | 1.168 \| 0.804 |
   | without the rail guides | 0.946 \| 0.748 | 0.767 \| 0.835 | 1.099 \| 0.930 | 0.958 \| 0.691 |
   | and 0.1 mm fins | 0.438 \| 0.584 | 0.428 \| 0.637 | 0.590 \| 0.701 | 0.431 \| 0.447 |
   | and no fins (bare body) | 0.425 \| 0.497 | 0.419 \| 0.553 | 0.573 \| 0.627 | 0.411 \| 0.389 |

   * *Launch guides.* RASAero II charges the simple rocket's single lug (it models two) 0.451 of Cd at Mach 0.3 and 0.8 (Bowshock: 0.033, OpenRocket's whole-rocket Cd is 0.634), the dual-parachute
     rocket's rail guides 0.197 at Mach 0.3 (Bowshock 0.051). Its lug drag does not depend on the lug's length (the same rocket with the lug half as long gives the same Cd to
     four digits at every Mach number) and is large for a lug that is 28 % of the body diameter: it is a function of the diameter that is meant for a lug on a larger rocket
     (RASAero II's examples are 3-6 in bodies). The file holds `LaunchLugDiameter` 0.276 in and `LaunchLugLength` 1.378 in as the manual describes them; it was not tried with another diameter.
   * *Fin thickness.* The thin-fin and thick-fin rows differ by 0.375 (simple, 3 × 1.18 in × 0.079 in fins: their thickness face is 0.37 of the reference area) and 0.509 (dual parachute) in
     RASAero II at Mach 0.3, against 0.038 and 0.164 in Bowshock. RASAero II charges a thick leading and trailing edge in full at every Mach number; Bowshock's thickness drag is a
     fraction of it subsonically and reaches 60 % of RASAero II's at Mach 2 (0.248 against 0.418 on the simple rocket). The subscale rocket has no guides and NACA fins 3 mm thick, and is where the three programs
     agree best: Bowshock is -14.5 % (Mach 0.3) and +7.2 % (Mach 0.8) from RASAero II, whose Cd is +5.6 % and -12.4 % from OpenRocket's. (The Spaceport final's 30 % comes from its guides, one
     6.17 in-body rail guide per stage, which RASAero II models as two.)
   * *Bare body.* With neither, Bowshock is 17-23 % above RASAero II at Mach 0.3 and 32-44 % at Mach 0.8, 9-14 % at Mach 1.2, and 4-6 % **below** at Mach 2. Not roughness or
     transition: on RASAero II's default smooth surface with laminar-to-turbulent flow (`Aero::perfect_finish`, zero roughness) the same bare bodies read +14.8 % and +20.5 % at
     Mach 0.3 and +9.7 %, +6.8 % at Mach 2 (the full output has the rows). Bowshock's subsonic body drag is friction (0.365 on the dual-parachute body) plus a base term of 0.132 that grows to
     0.203 at Mach 0.8; OpenRocket's base term is the same (0.121 at Mach 0.1), RASAero II's total is flat to Mach 0.8. [INFERENCE] The base-drag model is the difference: RASAero II does not
     publish its drag by source, so this was not isolated.
2. **The ogive nose, with RASAero II as the third opinion: it sides with Bowshock.** The OpenRocket comparison's item 1 is that OpenRocket's code gives a tangent ogive almost no
   wave drag (0.0004 of Cd at Mach 2 against Bowshock's 0.07), so changing the simple rocket's nose to a cone, which changes nothing else, changes OpenRocket's Cd by **+11.6 % at Mach 1.2 and
   +8.7 % at Mach 2** and Bowshock's by -1.1 % and -1.1 %. RASAero II's: **+0.1 % and -0.5 %** (Mach 0.8: OpenRocket +0.6 %, Bowshock -0.5 %, RASAero II -1.0 %). On the bare body at Mach 2, Bowshock's 0.362 is
   3.6 % below RASAero II's 0.376, while replacing its nose pressure drag (0.068) by OpenRocket's (0.0004) would give 0.295, 22 % below RASAero II's. At Mach 1.2 the bare-body comparison is
   less clean (Bowshock +14 %, the same swap -8 %) because the body's friction and base terms differ there too (item 1), so RASAero II supports Bowshock's nose at Mach 2 and does not
   contradict it at 1.2. Nothing changed in Bowshock for this.
3. **CNα and CP: Barrowman agrees, supersonic fin lift agrees with Bowshock's two-surface slope.** At Mach 0.3 Bowshock's CNα is within +0.6 .. +1.9 % of RASAero II's and the CP within
   0.02 cal on all six rockets (OpenRocket the same, as in its own comparison). Above Mach 0.3 Bowshock's CNα and CP follow the Prandtl-Glauert growth of the fin lift (OpenRocket does the same):
   +5..+9 % in CNα and +0.2..+0.26 cal aft in CP at Mach 0.8 (+17 % on the two-stage), where RASAero II keeps the Barrowman value to Mach 1. Supersonically (Mach 1.2 and 2) RASAero II's CNα is
   **1.2-2.3 times OpenRocket's, and Bowshock's is -20..+9 % from RASAero II's**: Mach 2: 8.96 | 15.92 | 16.77 (OpenRocket | Bowshock | RASAero II, simple rocket), 10.03 | 18.06 | 19.58 (dual parachute), 13.18 | 24.35 | 22.34
   (Spaceport final), 9.12 | 16.24 | 17.59 (subscale), 11.36 | 20.73 | 25.63 (two-stage). This is independent support for item 5 of the OpenRocket comparison (Bowshock's supersonic fin slope is twice the one it used to share
   with OpenRocket, from the shock-expansion flat plate): RASAero II also gives the doubled slope. The supersonic CP of RASAero II lies between OpenRocket's (forward) and Bowshock's (aft),
   about three times nearer to Bowshock's (dual parachute at Mach 2: 1.146 | 1.258 | 1.228 m): Bowshock's CP is aft of RASAero II's by up to 0.9 cal at Mach 1.2-2 on five rockets (+0.14 cal on
   the two-stage). Near Mach 1 CNα differs more (to -29 % at Mach 1.05 on the dual-parachute rocket). [INFERENCE] RASAero II's CNα steps up there where Bowshock's quartic interpolation rises later; not isolated.
4. **Power-on drag.** RASAero II's nozzle credit (power-on minus power-off Cd, nozzle exit as Bowshock estimates it) is 0.0071 on the simple rocket at Mach 0.3, 0.0157 on the dual-parachute rocket and
   0.0020 on the two-stage; Bowshock's is 0.0171, 0.0380 and 0.0046, 2.3-2.4 times larger subsonically, and equal to within 20 % at Mach 2 (0.0193 | 0.0162 on the simple rocket). The
   exhaust base-drag credit of item 3 of the OpenRocket comparison is thus larger in Bowshock than in RASAero II subsonically.
5. **Reynolds number** is not a source of any difference: it agrees to 0.00 % (Method).

Not compared: the rockets with pods and the tube-fin rocket (RASAero II has neither); angles of attack other than zero; Mach numbers above 2 (RASAero II goes to 25; Bowshock's table
stops at 8); flights (RASAero II's flight simulation needs its own motor database; the apogee agreement of Bowshock's flights with RASAero II's own is in the CFD validation notes
for six flown rockets).

## The RASAero II file, and driving the program

`.CDX1` is XML in inches (the sample `AeroPac104KStageOne&Two-2.CDX1` of RASAero II's own folder, and files it saved, give every element name and string; the unit tests of `cdx1` pin the
element structure of that example). Two things worth knowing about the program: it keeps a file open after failing to read it (a second try of the same name reports a sharing violation, so a
bad file needs a new name), and the power-on drag needs a simulation (a motor of its own database) in the file even for Aero Plots.
Driving it for the comparison: `tools/compare-rasaero/drive.sh` opens each file (File > Open), clicks *Aero Plots* (and *Sustainer+Booster* for a staged rocket), and writes the CSV
(File > Export > To CSV File); it checks that RASAero II is the front application before every click and stops otherwise.
