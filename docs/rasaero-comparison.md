# Bowshock vs RASAero II

How do Bowshock's aerodynamics compare to RASAero II's on the same rockets? Measured with RASAero II 1.0.2.0 (Rogers Aeroscience, run under CrossOver), the
exporter `bowshock_model::cdx1` (the Analyze **Export > RASAero .CDX1** button writes the same file) and the `compare_rasaero` example of `bowshock-sim`.
This revision follows further reworks of Bowshock's own aerodynamics, after the earlier one of the supersonic aerodynamics (finite-span fin lift and CP, exact cone and shock-expansion nose drag, fin drag on the fin's own
chord, Jorgensen crossflow body lift; `docs/aero-references.md` lists each method with its published source): the **drag revision** (Hoerner base drag, Moore and Hymer's power-on base drag, published finish roughness, a transonic fin wave-drag ramp), the **lift revisions** (Rep. 1307 body-fin carry-over, subsonic and supersonic, lift of the cylinder behind the nose, wing-tail interference of fin sets in tandem, Hoerner's boundary-layer displacement lift of long bodies) and, last, the **bound on the power-on jet model** and the **Stoney boat-tail pressure drag** (`docs/aero-changelog.md`). Bowshock's own model-form uncertainty per Mach band now exists (`docs/aero-calibration.md`; end of item 3 below).
**Regenerated 2026-12-10** with `docs/aero-changelog.md` entry 28 (the rail-button term is the measured cylinder of RAE TM Aero 1538: the dual-parachute rocket's guide term 0.050 / 0.067 / 0.092 / 0.068 / 0.063 / 0.063 at Mach 0.3 / 0.8 / 1.2 / 2 / 3 / 4 became 0.044 / 0.060 / 0.086 / 0.068 / 0.064 / 0.066, its Cd against RASAero II moved by -0.7 to +0.3 point; the Spaceport final and the two-stage rocket by at most 0.6; the tables below are of that tree, the prose of the earlier entries was not rewritten). Before that: regenerated 2026-12-09 at the model of commit `58229dc` with entry 21 (`SKIP_RASAERO=1 tools/compare-rasaero/run.sh`, the RASAero II CSVs of the previous run reused). **Entry 21 (an airfoil fin's leading edge is charged on the nose circle of its section, not on a cylinder as thick as the fin) lowered the Cd of the two Spaceport rockets, whose fins are airfoils (written as RASAero II's `Subsonic NACA`), at every Mach number and most above Mach 1**: the final from -26.8 / -32.3 / -17.7 / -20.9 / -25.7 / -28.4 % against RASAero II at Mach 0.3 / 0.8 / 1.2 / 2 / 3 / 4 to -27.2 / -34.9 / -26.6 / -37.1 / -47.7 / -54.2 %, the subscale from -15.6 / -11.9 / -4.5 / -8.3 / -11.4 / -13.4 % to -16.7 / -23.1 / -23.6 / -37.1 / -48.3 / -55.9 %; the four rockets with plate fins did not move. The evidence is tunnel data on round-nosed sections to Mach 1.9 (entry 21); nothing measured covers Mach 2-4, where RASAero II's fin drag is now more than twice Bowshock's on these two rockets. The sentences of the history sections below that quote the two Spaceport rockets were written before entry 21 unless they say otherwise. **Entry 20 (the subsonic base law) moved Bowshock's Cd below Mach 1 by about 0.02** (Mach 0.3 power-off Δ against RASAero II -33 % → -31 % on average; above Mach 1 nothing moved), and the tables and quoted numbers were regenerated again from it. Earlier in the day, before entry 20: the Cd rows did not move; CNα and CP moved slightly (dual-parachute CNα at Mach 0.3 18.38 → 18.44, worst CP -1.253 → -1.268 cal), and the Results, static and three-way tables and the numbers quoted from them below are the new ones. The history sections ("What this revision changed") keep the numbers of their own dates.
RASAero II was **not run again**: its CSVs and `.CDX1` files are the stored outputs of the previous revision (the exporter and RASAero II's numbers are unchanged; the importer maps the finish to the same Rough Camouflage Paint), and only Bowshock's side was recomputed (`SKIP_RASAERO=1`). The tables are re-measured, the sweep goes to Mach 4, and the section *What this revision changed* gives before and after.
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
  only two such notes: *Regular paint, 20 µm, is written as Rough Camouflage Paint, 30.5 µm* (this was the note of all six while the importer gave OpenRocket's 60 µm "regular paint" Bowshock's "Regular paint", the published 20 µm row; the importer now keeps OpenRocket's 60 µm as a custom finish, and the note reads *Custom (60 µm) is written as Rough Camouflage Paint, 30.5 µm* for those rockets: RASAero II's nearest roughness is the same 30.5 µm, so the stored RASAero II runs stay valid), and one rail guide per stage on the Spaceport final and one launch lug on the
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
| A simple model rocket | -42.1% | -40.0% | -42.1% | 37.3 % | -43.4% | +32.6% / -14.4% | +0.262 / -0.884 |
| simple rocket, conical nose | -42.4% | -39.1% | -42.4% | 37.2 % | -42.7% | +32.6% / -13.2% | +0.234 / -0.948 |
| Dual parachute deployment | -41.6% | -34.2% | -41.6% | 32.6 % | -42.0% | +33.0% / -9.3% | +0.394 / -1.268 |
| Two-stage rocket | -40.6% | -36.8% | -40.6% | 33.6 % | -40.6% | +45.5% / -10.7% | +0.237 / -0.715 |
| **Spaceport final** (user) | -53.8% | -35.4% | -53.8% | 39.8 % | -54.7% | +40.5% / +28.8% | +0.342 / +0.666 |
| **Spaceport subscale Rev 4** (user) | -55.9% | -23.1% | -55.9% | 36.6 % | -56.3% | +46.5% / +29.2% | +0.480 / -0.659 |

Static aerodynamics, alpha 0 (the rockets above; Cd on the reference area; CP in inches from the nose tip; the full tables, with Bowshock's drag by source, are in
`docs/rasaero-comparison-tables.md`):

| rocket | Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | CNα BS at 4° | CP RAS (in) | CP BS (in) | ΔCP (cal) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A simple model rocket | 0.3 | 0.9614 | 0.5786 | -39.8% | 0.9543 | 0.5414 | -43.3% | 11.876 | 15.026 | +26.5% | 16.117 | 12.57 | 12.83 | +0.256 |
| A simple model rocket | 0.8 | 0.9642 | 0.6019 | -37.6% | 0.9540 | 0.5636 | -40.9% | 11.876 | 15.744 | +32.6% | 16.888 | 12.57 | 12.79 | +0.215 |
| A simple model rocket | 1.2 | 1.3773 | 0.9665 | -29.8% | 1.3581 | 1.0353 | -23.8% | 19.215 | 19.513 | +1.6% | 20.860 | 13.27 | 13.19 | -0.080 |
| A simple model rocket | 2 | 1.1531 | 0.7599 | -34.1% | 1.1338 | 0.7663 | -32.4% | 16.769 | 14.491 | -13.6% | 16.093 | 13.07 | 12.43 | -0.648 |
| A simple model rocket | 3 | 0.9960 | 0.6152 | -38.2% | 0.9799 | 0.6072 | -38.0% | 13.052 | 11.219 | -14.0% | 12.838 | 12.36 | 11.54 | -0.828 |
| A simple model rocket | 4 | 0.9196 | 0.5327 | -42.1% | 0.9085 | 0.5248 | -42.2% | 11.027 | 9.491 | -13.9% | 11.150 | 11.71 | 10.84 | -0.884 |
| simple rocket, conical nose | 0.3 | 0.9495 | 0.5797 | -38.9% | 0.9424 | 0.5416 | -42.5% | 11.876 | 15.026 | +26.5% | 16.067 | 12.71 | 12.93 | +0.229 |
| simple rocket, conical nose | 0.8 | 0.9525 | 0.6039 | -36.6% | 0.9423 | 0.5646 | -40.1% | 11.876 | 15.744 | +32.6% | 16.836 | 12.71 | 12.89 | +0.183 |
| simple rocket, conical nose | 1.2 | 1.3797 | 0.9707 | -29.6% | 1.3605 | 1.0395 | -23.6% | 18.951 | 19.513 | +3.0% | 20.798 | 13.48 | 13.27 | -0.210 |
| simple rocket, conical nose | 2 | 1.1459 | 0.7520 | -34.4% | 1.1266 | 0.7583 | -32.7% | 16.547 | 14.491 | -12.4% | 16.021 | 13.28 | 12.54 | -0.745 |
| simple rocket, conical nose | 3 | 0.9850 | 0.6051 | -38.6% | 0.9690 | 0.5971 | -38.4% | 12.786 | 11.219 | -12.3% | 12.766 | 12.59 | 11.69 | -0.920 |
| simple rocket, conical nose | 4 | 0.9068 | 0.5222 | -42.4% | 0.8956 | 0.5143 | -42.6% | 10.659 | 9.491 | -11.0% | 11.078 | 11.93 | 11.00 | -0.940 |
| Dual parachute deployment | 0.3 | 1.1434 | 0.7848 | -31.4% | 1.1277 | 0.7516 | -33.3% | 14.621 | 18.438 | +26.1% | 20.494 | 47.39 | 48.24 | +0.383 |
| Dual parachute deployment | 0.8 | 1.0194 | 0.7898 | -22.5% | 0.9966 | 0.7558 | -24.2% | 14.621 | 19.449 | +33.0% | 21.528 | 47.39 | 48.10 | +0.321 |
| Dual parachute deployment | 1.2 | 1.3841 | 1.0245 | -26.0% | 1.3415 | 1.0398 | -22.5% | 23.026 | 24.412 | +6.0% | 26.754 | 49.41 | 49.77 | +0.160 |
| Dual parachute deployment | 2 | 1.1678 | 0.8133 | -30.4% | 1.1249 | 0.8018 | -28.7% | 19.582 | 18.002 | -8.1% | 20.590 | 48.36 | 47.21 | -0.515 |
| Dual parachute deployment | 3 | 1.0319 | 0.6441 | -37.6% | 0.9963 | 0.6232 | -37.4% | 14.435 | 13.108 | -9.2% | 15.321 | 45.65 | 43.43 | -0.996 |
| Dual parachute deployment | 4 | 0.9496 | 0.5549 | -41.6% | 0.9248 | 0.5367 | -42.0% | 11.779 | 10.800 | -8.3% | 12.411 | 43.17 | 40.34 | -1.268 |
| Two-stage rocket | 0.3 | 1.3557 | 0.9014 | -33.5% | 1.3537 | 0.8629 | -36.3% | 28.536 | 35.840 | +25.6% | 37.404 | 60.64 | 61.17 | +0.133 |
| Two-stage rocket | 0.8 | 1.1300 | 0.9307 | -17.6% | 1.1272 | 0.8911 | -21.0% | 28.536 | 41.515 | +45.5% | 43.095 | 60.64 | 61.59 | +0.237 |
| Two-stage rocket | 1.2 | 1.7934 | 1.2857 | -28.3% | 1.7882 | 1.3864 | -22.5% | 48.725 | 48.965 | +0.5% | 50.653 | 62.57 | 62.65 | +0.020 |
| Two-stage rocket | 2 | 1.6475 | 1.0933 | -33.6% | 1.6423 | 1.1020 | -32.9% | 25.632 | 23.130 | -9.8% | 24.603 | 59.20 | 57.52 | -0.421 |
| Two-stage rocket | 3 | 1.5127 | 0.9301 | -38.5% | 1.5084 | 0.9288 | -38.4% | 17.738 | 15.854 | -10.6% | 16.394 | 55.58 | 53.28 | -0.574 |
| Two-stage rocket | 4 | 1.4207 | 0.8445 | -40.6% | 1.4177 | 0.8425 | -40.6% | 13.986 | 12.726 | -9.0% | 13.303 | 53.07 | 50.21 | -0.715 |
| **Spaceport final** (user) | 0.3 | 0.8252 | 0.5962 | -27.8% | 0.8115 | 0.5624 | -30.7% | 18.506 | 24.824 | +34.1% | 27.454 | 138.41 | 140.47 | +0.333 |
| **Spaceport final** (user) | 0.8 | 0.8980 | 0.5804 | -35.4% | 0.8782 | 0.5457 | -37.9% | 18.506 | 26.004 | +40.5% | 28.438 | 138.41 | 140.20 | +0.289 |
| **Spaceport final** (user) | 1.2 | 1.0545 | 0.7730 | -26.7% | 1.0175 | 0.8011 | -21.3% | 25.761 | 32.248 | +25.2% | 34.408 | 141.38 | 145.00 | +0.587 |
| **Spaceport final** (user) | 2 | 0.8586 | 0.5382 | -37.3% | 0.8213 | 0.5464 | -33.5% | 22.342 | 25.421 | +13.8% | 26.213 | 137.83 | 137.68 | -0.025 |
| **Spaceport final** (user) | 3 | 0.7097 | 0.3717 | -47.6% | 0.6788 | 0.3560 | -47.6% | 16.606 | 18.249 | +9.9% | 19.114 | 131.25 | 129.67 | -0.257 |
| **Spaceport final** (user) | 4 | 0.6279 | 0.2903 | -53.8% | 0.6063 | 0.2749 | -54.7% | 13.402 | 14.651 | +9.3% | 15.690 | 125.11 | 122.81 | -0.372 |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.7226 | 0.6020 | -16.7% | 0.7157 | 0.5707 | -20.3% | 16.750 | 22.598 | +34.9% | 25.216 | 67.14 | 68.52 | +0.459 |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.7559 | 0.5810 | -23.1% | 0.7459 | 0.5489 | -26.4% | 16.750 | 24.532 | +46.5% | 27.183 | 67.14 | 68.43 | +0.429 |
| **Spaceport subscale Rev 4** (user) | 1.2 | 1.1373 | 0.8690 | -23.6% | 1.1187 | 0.9392 | -16.0% | 24.587 | 31.762 | +29.2% | 34.703 | 68.97 | 70.72 | +0.584 |
| **Spaceport subscale Rev 4** (user) | 2 | 0.9429 | 0.5931 | -37.1% | 0.9242 | 0.6107 | -33.9% | 17.585 | 18.581 | +5.7% | 21.453 | 65.37 | 64.22 | -0.382 |
| **Spaceport subscale Rev 4** (user) | 3 | 0.7897 | 0.4081 | -48.3% | 0.7742 | 0.4018 | -48.1% | 12.717 | 13.180 | +3.6% | 15.087 | 60.14 | 58.26 | -0.627 |
| **Spaceport subscale Rev 4** (user) | 4 | 0.7052 | 0.3112 | -55.9% | 0.6943 | 0.3038 | -56.3% | 10.429 | 10.822 | +3.8% | 11.640 | 55.71 | 53.74 | -0.659 |

Three-way, alpha 0, power-off (OpenRocket 23.09's numbers from `docs/openrocket-comparison.md`'s harness, first flown configuration, now run to Mach 4; CP in metres from the nose tip):

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| Dual parachute deployment | 0.3 | 0.8148 \| 0.7848 \| 1.1434 | 14.71 \| 18.44 \| 14.62 | 1.2047 \| 1.2254 \| 1.2037 | -3.7% | -31.4% | +40.3% |
| Dual parachute deployment | 0.8 | 0.8969 \| 0.7898 \| 1.0194 | 15.33 \| 19.45 \| 14.62 | 1.2161 \| 1.2218 \| 1.2037 | -11.9% | -22.5% | +13.7% |
| Dual parachute deployment | 1.2 | 0.9030 \| 1.0245 \| 1.3841 | 16.23 \| 24.41 \| 23.03 | 1.2347 \| 1.2642 \| 1.2551 | +13.5% | -26.0% | +53.3% |
| Dual parachute deployment | 2 | 0.7008 \| 0.8133 \| 1.1678 | 10.03 \| 18.00 \| 19.58 | 1.1457 \| 1.1991 \| 1.2283 | +16.1% | -30.4% | +66.6% |
| Dual parachute deployment | 3 | 0.5684 \| 0.6441 \| 1.0319 | 6.92 \| 13.11 \| 14.44 | 1.0340 \| 1.1032 \| 1.1596 | +13.3% | -37.6% | +81.5% |
| Dual parachute deployment | 4 | 0.4822 \| 0.5549 \| 0.9496 | 5.59 \| 10.80 \| 11.78 | 0.9477 \| 1.0248 \| 1.0966 | +15.1% | -41.6% | +96.9% |
| simple rocket, conical nose | 0.3 | 0.6302 \| 0.5797 \| 0.9495 | 11.97 \| 15.03 \| 11.88 | 0.3231 \| 0.3285 \| 0.3227 | -8.0% | -38.9% | +50.7% |
| simple rocket, conical nose | 0.8 | 0.8091 \| 0.6039 \| 0.9525 | 12.64 \| 15.74 \| 11.88 | 0.3276 \| 0.3273 \| 0.3227 | -25.4% | -36.6% | +17.7% |
| simple rocket, conical nose | 1.2 | 0.9823 \| 0.9707 \| 1.3797 | 13.87 \| 19.51 \| 18.95 | 0.3357 \| 0.3371 \| 0.3424 | -1.2% | -29.6% | +40.4% |
| simple rocket, conical nose | 2 | 0.7412 \| 0.7520 \| 1.1459 | 8.96 \| 14.49 \| 16.55 | 0.3136 \| 0.3186 \| 0.3372 | +1.5% | -34.4% | +54.6% |
| simple rocket, conical nose | 3 | 0.6067 \| 0.6051 \| 0.9850 | 6.26 \| 11.22 \| 12.79 | 0.2839 \| 0.2968 \| 0.3198 | -0.3% | -38.6% | +62.4% |
| simple rocket, conical nose | 4 | 0.5285 \| 0.5222 \| 0.9068 | 5.11 \| 9.49 \| 10.66 | 0.2612 \| 0.2795 \| 0.3030 | -1.2% | -42.4% | +71.6% |
| A simple model rocket | 0.3 | 0.6339 \| 0.5786 \| 0.9614 | 11.97 \| 15.03 \| 11.88 | 0.3198 \| 0.3258 \| 0.3194 | -8.7% | -39.8% | +51.7% |
| A simple model rocket | 0.8 | 0.8046 \| 0.6019 \| 0.9642 | 12.64 \| 15.74 \| 11.88 | 0.3244 \| 0.3247 \| 0.3194 | -25.2% | -37.6% | +19.8% |
| A simple model rocket | 1.2 | 0.8798 \| 0.9665 \| 1.3773 | 13.87 \| 19.51 \| 19.22 | 0.3327 \| 0.3351 \| 0.3371 | +9.9% | -29.8% | +56.6% |
| A simple model rocket | 2 | 0.6821 \| 0.7599 \| 1.1531 | 8.96 \| 14.49 \| 16.77 | 0.3090 \| 0.3158 \| 0.3320 | +11.4% | -34.1% | +69.1% |
| A simple model rocket | 3 | 0.5583 \| 0.6152 \| 0.9960 | 6.26 \| 11.22 \| 13.05 | 0.2774 \| 0.2932 \| 0.3139 | +10.2% | -38.2% | +78.4% |
| A simple model rocket | 4 | 0.4841 \| 0.5327 \| 0.9196 | 5.11 \| 9.49 \| 11.03 | 0.2533 \| 0.2752 \| 0.2973 | +10.0% | -42.1% | +90.0% |
| **Spaceport final** (user) | 0.3 | 0.6377 \| 0.5962 \| 0.8252 | 18.63 \| 24.82 \| 18.51 | 3.5186 \| 3.5679 \| 3.5157 | -6.5% | -27.8% | +29.4% |
| **Spaceport final** (user) | 0.8 | 0.7549 \| 0.5804 \| 0.8980 | 19.44 \| 26.00 \| 18.51 | 3.5487 \| 3.5610 \| 3.5157 | -23.1% | -35.4% | +19.0% |
| **Spaceport final** (user) | 1.2 | 0.7838 \| 0.7730 \| 1.0545 | 21.00 \| 32.25 \| 25.76 | 3.5822 \| 3.6830 \| 3.5910 | -1.4% | -26.7% | +34.5% |
| **Spaceport final** (user) | 2 | 0.5849 \| 0.5382 \| 0.8586 | 13.18 \| 25.42 \| 22.34 | 3.3577 \| 3.4970 \| 3.5008 | -8.0% | -37.3% | +46.8% |
| **Spaceport final** (user) | 3 | 0.4558 \| 0.3717 \| 0.7097 | 8.84 \| 18.25 \| 16.61 | 3.1025 \| 3.2935 \| 3.3339 | -18.5% | -47.6% | +55.7% |
| **Spaceport final** (user) | 4 | 0.3767 \| 0.2903 \| 0.6279 | 7.00 \| 14.65 \| 13.40 | 2.8950 \| 3.1193 \| 3.1777 | -22.9% | -53.8% | +66.7% |
| **Spaceport subscale Rev 4** (user) | 0.3 | 0.6842 \| 0.6020 \| 0.7226 | 16.93 \| 22.60 \| 16.75 | 1.7074 \| 1.7404 \| 1.7054 | -12.0% | -16.7% | +5.6% |
| **Spaceport subscale Rev 4** (user) | 0.8 | 0.8625 \| 0.5810 \| 0.7559 | 18.24 \| 24.53 \| 16.75 | 1.7252 \| 1.7381 \| 1.7054 | -32.6% | -23.1% | -12.4% |
| **Spaceport subscale Rev 4** (user) | 1.2 | 0.9348 \| 0.8690 \| 1.1373 | 18.59 \| 31.76 \| 24.59 | 1.7372 \| 1.7963 \| 1.7518 | -7.0% | -23.6% | +21.7% |
| **Spaceport subscale Rev 4** (user) | 2 | 0.7472 \| 0.5931 \| 0.9429 | 9.12 \| 18.58 \| 17.59 | 1.5491 \| 1.6312 \| 1.6604 | -20.6% | -37.1% | +26.2% |
| **Spaceport subscale Rev 4** (user) | 3 | 0.6144 \| 0.4081 \| 0.7897 | 6.36 \| 13.18 \| 12.72 | 1.3782 \| 1.4799 \| 1.5277 | -33.6% | -48.3% | +28.5% |
| **Spaceport subscale Rev 4** (user) | 4 | 0.5325 \| 0.3112 \| 0.7052 | 5.18 \| 10.82 \| 10.43 | 1.2498 \| 1.3649 \| 1.4151 | -41.6% | -55.9% | +32.4% |
| Two-stage rocket | 0.3 | 0.8946 \| 0.9014 \| 1.3557 | 29.06 \| 35.84 \| 28.54 | 1.5423 \| 1.5538 \| 1.5403 | +0.8% | -33.5% | +51.5% |
| Two-stage rocket | 0.8 | 1.0142 \| 0.9307 \| 1.1300 | 33.43 \| 41.51 \| 28.54 | 1.5640 \| 1.5643 \| 1.5403 | -8.2% | -17.6% | +11.4% |
| Two-stage rocket | 1.2 | 1.0695 \| 1.2857 \| 1.7934 | 35.00 \| 48.97 \| 48.72 | 1.5824 \| 1.5912 \| 1.5892 | +20.2% | -28.3% | +67.7% |
| Two-stage rocket | 2 | 0.9115 \| 1.0933 \| 1.6475 | 11.36 \| 23.13 \| 25.63 | 1.3977 \| 1.4610 \| 1.5038 | +19.9% | -33.6% | +80.7% |
| Two-stage rocket | 3 | 0.8024 \| 0.9301 \| 1.5127 | 7.73 \| 15.85 \| 17.74 | 1.2733 \| 1.3533 \| 1.4116 | +15.9% | -38.5% | +88.5% |
| Two-stage rocket | 4 | 0.7325 \| 0.8445 \| 1.4207 | 6.19 \| 12.73 \| 13.99 | 1.1756 \| 1.2752 \| 1.3479 | +15.3% | -40.6% | +94.0% |

## What this revision changed

Mean over the six rockets of Bowshock relative to RASAero II (and to OpenRocket, whose harness runs to Mach 4), **before → after**, where *before* is the previous revision of this document (the supersonic rework, but Fleeman's base drag and the Barrowman subsonic lift) and *after* the drag and lift revisions; RASAero II's and OpenRocket's numbers are the same stored runs on both sides (signed mean, with the mean of the absolute values in brackets; CP in calibers, Bowshock minus the other program):

| quantity | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| Cd off vs RASAero (%) | -24.3 → -32.8 (mean abs 24.3 → 32.8) | -11.8 → -25.3 (mean abs 14.0 → 25.3) | -22.9 → -22.6 (mean abs 22.9 → 22.6) | -27.4 → -26.9 (mean abs 27.4 → 26.9) | -30.7 → -31.7 (mean abs 30.7 → 31.7) | -33.2 → -34.8 (mean abs 33.2 → 34.8) |
| Cd off vs OpenRocket (%) | +3.0 → -8.4 (mean abs 3.2 → 8.4) | -2.8 → -17.6 (mean abs 6.2 → 17.6) | +11.3 → +11.7 (mean abs 12.2 → 12.1) | +12.9 → +13.4 (mean abs 13.3 → 13.4) | +13.3 → +11.4 (mean abs 13.7 → 11.5) | +15.1 → +12.0 (mean abs 15.7 → 12.4) |
| CNa(a=0) vs RASAero CNa(0-4) (%) | +1.0 → +28.6 (mean abs 1.0 → 28.6) | +8.1 → +38.1 (mean abs 8.1 → 38.1) | +8.0 → +10.7 (mean abs 8.9 → 10.7) | -3.6 → -4.4 (mean abs 9.4 → 10.6) | -2.4 → -5.8 (mean abs 7.5 → 10.0) | -4.1 → -5.3 (mean abs 7.4 → 9.3) |
| CNa(a=4deg) vs RASAero CNa(0-4) (%) | +12.2 → +39.8 (mean abs 12.2 → 39.8) | +19.4 → +49.4 (mean abs 19.4 → 49.4) | +16.0 → +18.6 (mean abs 16.0 → 18.6) | +6.0 → +5.3 (mean abs 8.6 → 9.2) | +8.2 → +4.7 (mean abs 11.4 → 8.1) | +6.5 → +5.2 (mean abs 9.3 → 7.0) |
| CNa(a=0) vs OpenRocket (%) | +0.0 → +27.4 (mean abs 0.0 → 27.4) | +0.0 → +27.8 (mean abs 0.0 → 27.8) | +45.4 → +49.1 (mean abs 45.4 → 49.1) | +84.4 → +83.3 (mean abs 84.4 → 83.3) | +100.5 → +93.7 (mean abs 100.5 → 93.7) | +99.5 → +97.1 (mean abs 99.5 → 97.1) |
| CP vs RASAero (cal) | +0.02 → +0.31 (mean abs 0.02 → 0.31) | +0.22 → +0.29 (mean abs 0.22 → 0.29) | +0.23 → +0.19 (mean abs 0.29 → 0.28) | +0.31 → -0.45 (mean abs 0.32 → 0.45) | -0.41 → -0.69 (mean abs 0.44 → 0.69) | -0.58 → -0.80 (mean abs 0.58 → 0.80) |
| CP vs OpenRocket (cal) | +0.00 → +0.29 (mean abs 0.00 → 0.29) | +0.00 → +0.07 (mean abs 0.00 → 0.07) | +0.42 → +0.37 (mean abs 0.42 → 0.37) | +1.43 → +0.68 (mean abs 1.43 → 0.68) | +1.24 → +0.96 (mean abs 1.24 → 0.96) | +1.38 → +1.15 (mean abs 1.38 → 1.15) |

(CNα at 4° is Bowshock's `stability(M, Re, 4°)`, the one that includes the crossflow body lift, against RASAero II's `CNalpha (0 to 4 deg)`; at α = 0 Bowshock has no body lift, and RASAero II's value includes its viscous term above Mach 1.)
What moved, and why:

* **Drag: Hoerner's base drag takes Bowshock's subsonic Cd away from RASAero II's on the whole rocket and onto it on the bare body.** The base term of the simple body is 0.055 at Mach 0.3 and 0.085 at 0.8 (Fleeman's `0.12 + 0.13 M²` gave 0.132 and 0.203), against RASAero II's 0.05 at Mach 0.3. The bare simple and dual-parachute bodies are now +0.5 % / +6.0 % and -2.5 % / +0.6 % from RASAero II at Mach 0.3 / 0.8 (before +23 % / +41 % and +17 % / +31 %),
   so what is left of the whole-rocket gap (-24 % → -33 % at Mach 0.3 and -12 % → -25 % at Mach 0.8 on average with the drag revision, then -31 % and -26 % with the subsonic base level of entry 20: the base term Bowshock lost was a part of the difference that favoured it; -31 % and -28 % with the airfoil leading edge of entry 21, which also took the means above Mach 1 from -22.6 / -26.9 / -31.7 / -34.8 % at Mach 1.2 / 2 / 3 / 4 to -27.2 / -34.5 / -41.5 / -46.2 %) is the launch guides and the fin edges of item 1 below, not the body. From Mach 1.2 the means moved by 1.5 points or less (-22.9 → -22.6 % at 1.2, -33.2 → -34.8 % at 4): the base curve above Mach 1 was already the published one, and the fin wave-drag ramp acts around Mach 1. Against OpenRocket the sign of the subsonic difference flipped (+3.0 → -8.4 % at Mach 0.3, -2.8 → -17.6 % at 0.8; -5.8 % and -18.6 % after entry 20).
* **Lift: subsonic CNα goes away from RASAero II (and OpenRocket), supersonic CNα at α = 0 a few points further below it, the 4° slope closer.** The subsonic fin lift carries the body carry-over `K_B(W)` of Rep. 1307, `(1 + τ)²` where RASAero II and OpenRocket have Barrowman's `1 + τ`, and the long bodies carry the boundary-layer displacement lift of Hoerner and Borst (ch. XIX): CNα against RASAero II is **+1 % → +29 % at Mach 0.3** (+25 .. +35 % per rocket) and +8 % → +38 % at Mach 0.8 (+32 .. +46 %), and the CP is 0.31 cal aft of RASAero II's at Mach 0.3 (+0.02 before). Of the 28.6 %, the displacement lift is about one point and moved the CP 0.04 cal *forward* on average (the first two lift entries alone gave +27.4 % and +0.35 cal).
   The data of `docs/validation.md` side with Bowshock's value (Basic Finner subsonic, holdout CNα rms z 3.99 → 2.58 and Xcp 7.26 → 6.09 over the three lift entries; `docs/openrocket-comparison.md`, difference 2). At Mach 2 / 3 / 4 CNα at α = 0 is -4.4 / -5.8 / -5.3 % from RASAero II's (-3.6 / -2.4 / -4.1 % before) and at 4°, where RASAero II's slope is itself a secant, +5.3 / +4.7 / +5.2 % (+6.0 / +8.2 / +6.5 % before).
   The CP is now **forward** of RASAero II's from Mach 2 on: -0.45 / -0.69 / -0.80 cal on average at Mach 2 / 3 / 4 (+0.31 / -0.41 / -0.58 before), per rocket -0.4 .. -1.3 cal on the four small rockets and -0.01 .. -0.66 cal on the Spaceport final and subscale rocket at Mach 2-4. Against the data this is the direction the Arcas CP also points (table below: Bowshock's `x_cp` is now 6-8 % forward of the Arcas data), so RASAero II's further-aft CP is the better of the two there. Against OpenRocket the supersonic CP difference fell from +1.43 / +1.24 / +1.38 to +0.68 / +0.96 / +1.15 cal.
* **Power-on: the jet model is bounded below its data, which takes most of the power-on excess out.** Bowshock's power-on Cd was above its power-off Cd from Mach 1.2 (+0.51 on the two-stage rocket at Mach 1.2, +0.28 subscale, +0.18 Spaceport final, +0.16 simple, +0.08 dual-parachute: the earlier revision of item 4 below) because the Moore and Hymer correlation was extrapolated to a momentum-flux ratio below the lowest of its data; a98d087 (`docs/aero-changelog.md`, "Power-on base drag: bounds outside the data") ends that: the excess at Mach 1.2 is now +0.10 / +0.07 / +0.03 / +0.07 / +0.02 on the same five rockets and at Mach 2 -0.01 .. +0.02 (power-on below power-off on the dual-parachute rocket only). The worst power-on Cd difference against RASAero II per rocket is -21 % .. -44 % (it was +24 % on the subscale rocket).
* **Boat-tail drag (8bf5361, Stoney's pressure drag of boat-tails from Mach 1.2):** none of the six rockets has a boat-tail in the configuration compared, so their Cd columns do not move; it shows in the Arcas axial force below (`C_A,corr` without fins 23 % → 15 % low).

The earlier supersonic rework, in the order of the work (its numbers are as of that revision; the table above and the data table below are current):

1. **Supersonic fin lift and CP: finite-span linear theory instead of the 2-D plate.** CNα at α = 0 against RASAero II's moved from -17 % / -21 % (Mach 3 / 4) to -4 % / -7 % (-6 % / -5 % after the lift revisions, whose Rep. 1307 carry-over replaced the own fit mentioned below), and at Mach 1.5 from +25 % to 0 on the simple rocket (the 2-D plate had no tip loss).
   The theory was also compared directly with RASAero II's chart-based wing values on RASAero II's own (boundary-layer cut back) fin geometry: CLα within ±5 % on the simple, two-stage and subscale fins and ±9 % on the dual-parachute and Spaceport fins at Mach 1.2-4, fin centre of pressure within 0.03 root chords
   (`aero/wing_theory.rs`: Mach-box solution of the NACA TN 1860 / TN 2114 problem, checked against the Ackeret, Lagerstrom and slender-wing closed forms). With the fin lift alone the CP got **worse** at Mach 3-4 (+0.5 → +0.9 and +0.6 → +1.1 cal on average): the fin lift was larger and further aft, while the nose normal force stayed at the Mach-independent slender-body 2; the nose's lift on the cylinder behind it (Syvertson and Dennis) and the fin's body carry-over, then faded with Mach number as an own fit and since the lift revision taken from Rep. 1307's charts, brought the CP back to the data of that time
   (The same pattern is in the Arcas data, below.)
2. **Nose pressure drag: exact Taylor-Maccoll cone and second-order shock-expansion ogive.** The simple rocket's nose term at Mach 1.2 / 1.5 / 2 / 3 / 4 is 0.152 / 0.088 / 0.068 / 0.054 / 0.048 before and 0.070 / 0.065 / 0.061 / 0.055 / 0.052 after, RASAero II's 0.070 / 0.064 / 0.059 / 0.056 / 0.054;
   the conical nose 0.152 / 0.088 / 0.068 / 0.054 / 0.048 → 0.086 / 0.071 / 0.060 / 0.050 / 0.045 against 0.084 / 0.071 / 0.060 / 0.050 / 0.046. (Before, an ogive had the drag of the cone of the same length and base, 2.2 times RASAero II's at Mach 1.2.) The other four rockets agree with RASAero II's nose to ±0.008 at every Mach number.
3. **Fin drag: friction on the fin's own chord.** Fin friction uses the mean-chord Reynolds number and the roughness limit on the chord (Hoerner), a blunt trailing edge carries Hoerner's (subsonic) and Love's (supersonic, NACA TN 3819) base pressure, and sections with a round nose get Ackeret wave drag.
   The fin terms rise by 3 % (Mach 4) to 50 % (the subscale fins at Mach 1.2), the largest part being the friction (1.5-2.5 times), which also lifts the subsonic Cd (Mach 0.3: -31 % → -24 % against RASAero II, and from -6 % to +3 % against OpenRocket, which evaluates every component's friction at the rocket's length). No friction on the buried fin root was added: no published source supports it (Hoerner's junction drag is negative below t/c of about 8 %).
4. **Body crossflow lift from Jorgensen's crossflow drag coefficient.** At 4 degrees the viscous body lift now depends on the crossflow Mach and Reynolds number (Jorgensen NASA TN D-7228 / TR R-474) and no longer on a constant 1.1: at Mach 3 the viscous increment of the Spaceport final falls from 3.05 to 0.88 per radian (RASAero II 1.07) and the CP shift at 4° from -4.9 in to -1.2 in (RASAero II -1.8 in);
   the 25 mm model rockets have a subcritical crossflow Reynolds number and keep about 1.6 per radian where RASAero II has 0.2-0.5 (it assumes a supercritical coefficient).
5. **The exporter** writes the equal-area pair (see Method). RASAero II's Cd of the simple rocket at Mach 0.3 goes from 1.187 to 0.961, its Spaceport final from 0.863 to 0.825, and Bowshock's gap to it, together with the fin-friction change of 3, from -51 % to -34 % and from -30 % to -19 % on those rockets (the guides are still the biggest term, below).

Against published data (the Arcas sounding rocket, NASA TN D-4014, and the Basic Finner, DREV-TM-9703; `crates/bowshock-sim/tests/validation_arcas_anf.rs` runs them, and `nose_validation.rs` the nose data; mean |error| before the lift revision → now):

| data | before | now |
|---|---|---|
| Arcas `CN_alpha`, fins on (6 Mach numbers, 4° secant) | 11.7 % (bias +12 %) | 5.2 % (bias +5.2 %) |
| Arcas `CN_alpha`, fins off | 11.1 % | 21.3 % (bias +20.4 %: the lift behind the nose is too large here) |
| Arcas `x_cp` short / long model | 2.8 % / 3.6 % | 6.1 % / 8.2 % (both forward of the data) |
| Arcas fin axial force on - off | 31 % | 31 % (`C_A,corr` itself 19.6 % low with the fins, 15.0 % without; 25.5 % / 23.3 % before the boat-tail term) |
| Basic Finner `CN_alpha`, wind tunnel / free flight, Mach ≥ 1.05 | 2.3 % / 4.8 % | 5.2 % / 5.1 % |
| Basic Finner `x_cp`, wind tunnel / free flight | 1.7 % / 2.3 % | 2.0 % / 3.9 % |
| Basic Finner `C_D0` (double-wedge fins, no trailing-edge base; with the base drag of the real 0.08-caliber trailing edge added by hand, the test prints a mean error of 6.5 %, worst 12.2 %) | 17.9 % | 16.0 % |
| NASA SP-3004 exact cone `Cp` (138 cells) | within 3e-5 + 2e-4 Cp | unchanged (the test passes; worst deviation 0.68 of its tolerance) |
| Stoney TR R-100 nose drag, cone / K = 1 parabola, Mach ≥ 1.2 (mean abs `Cd`) | 0.0024 / 0.0037 | unchanged (nose drag was not touched by any of the revisions) |

So on the Arcas and Basic Finner data the lift revisions improved the fins-on CNα (Arcas 11.7 → 5.2 %) and made the CP, the fins-off CNα (the Arcas body alone, 11.1 → 21.3 %) and the Basic Finner CNα slightly worse (the third entry's displacement lift moved the Arcas fins-on CNα from 2.9 % to 5.2 % and the fins-off from 17.5 % to 21.3 %; its tolerances in `tests/validation_arcas_anf.rs` were widened accordingly). The improvement of the whole-model CNα and CP scorecard, which includes the subsonic and transonic points no table here covers, is in `docs/validation.md` (holdout CNα rms z 3.99 → 2.58, Xcp 7.26 → 6.09).

## Differences, and why

1. **Cd: RASAero II is above Bowshock on all six rockets at nearly every Mach number (mean |Δ| 11-37 %, worst case 16-42 % per rocket) and 11-97 % above OpenRocket on five of the six. The launch guides and the fin edges account for it; the bare body now agrees.** The same rocket with the guides
   removed, then the fins made 0.1 mm thick, then the fins removed (`compare_rasaero`, Cd power-off at Mach 0.3 / 0.8 / 1.2 / 2.0 / 3.0 / 4.0, RASAero II | Bowshock):

   *Simple rocket* (3 rounded fins 2 mm, 1 lug 7 × 35 mm on a 25 mm body; the lug is written as the equal-area pair):

   | variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
   |---|---|---|---|---|---|---|
   | the rocket | 0.9614 \| 0.5786 (-39.8%) | 0.9642 \| 0.6019 (-37.6%) | 1.3773 \| 0.9665 (-29.8%) | 1.1531 \| 0.7599 (-34.1%) | 0.9960 \| 0.6152 (-38.2%) | 0.9196 \| 0.5327 (-42.1%) |
   | halflug | 0.9614 \| 0.5722 (-40.5%) | 0.9642 \| 0.5957 (-38.2%) | 1.3773 \| 0.9603 (-30.3%) | 1.1531 \| 0.7538 (-34.6%) | 0.9960 \| 0.6090 (-38.8%) | 0.9196 \| 0.5266 (-42.7%) |
   | nolugs | 0.7360 \| 0.5461 (-25.8%) | 0.7388 \| 0.5659 (-23.4%) | 1.0456 \| 0.9265 (-11.4%) | 0.8133 \| 0.7173 (-11.8%) | 0.6562 \| 0.5717 (-12.9%) | 0.5810 \| 0.4891 (-15.8%) |
   | thinfins | 0.3612 \| 0.4987 (+38.1%) | 0.3570 \| 0.4795 (+34.3%) | 0.5430 \| 0.6492 (+19.6%) | 0.3957 \| 0.4666 (+17.9%) | 0.2881 \| 0.3210 (+11.4%) | 0.2324 \| 0.2399 (+3.3%) |
   | bare | 0.3414 \| 0.3629 (+6.3%) | 0.3369 \| 0.3491 (+3.6%) | 0.5185 \| 0.5272 (+1.7%) | 0.3760 \| 0.3748 (-0.3%) | 0.2700 \| 0.2562 (-5.1%) | 0.2150 \| 0.1920 (-10.7%) |
   | bare, smooth surface, laminar to turbulent | 0.2586 \| 0.2742 (+6.0%) | 0.2492 \| 0.2597 (+4.2%) | 0.4317 \| 0.4418 (+2.3%) | 0.3188 \| 0.3226 (+1.2%) | 0.2361 \| 0.2341 (-0.9%) | 0.1857 \| 0.1861 (+0.2%) |

   *Dual parachute* (3 square fins 2.4 mm, 2 rail guides on a 57 mm body):

   | variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
   |---|---|---|---|---|---|---|
   | the rocket | 1.1434 \| 0.7848 (-31.4%) | 1.0194 \| 0.7898 (-22.5%) | 1.3841 \| 1.0245 (-26.0%) | 1.1678 \| 0.8133 (-30.4%) | 1.0319 \| 0.6441 (-37.6%) | 0.9496 \| 0.5549 (-41.6%) |
   | halflug | 1.1434 \| 0.7848 (-31.4%) | 1.0194 \| 0.7898 (-22.5%) | 1.3841 \| 1.0245 (-26.0%) | 1.1678 \| 0.8133 (-30.4%) | 1.0319 \| 0.6441 (-37.6%) | 0.9496 \| 0.5549 (-41.6%) |
   | nolugs | 0.9462 \| 0.7404 (-21.7%) | 0.7673 \| 0.7300 (-4.9%) | 1.0993 \| 0.9384 (-14.6%) | 0.9577 \| 0.7455 (-22.2%) | 0.8219 \| 0.5806 (-29.4%) | 0.7396 \| 0.4886 (-33.9%) |
   | thinfins | 0.4376 \| 0.5702 (+30.3%) | 0.4281 \| 0.5452 (+27.4%) | 0.5902 \| 0.6787 (+15.0%) | 0.4311 \| 0.4875 (+13.1%) | 0.3105 \| 0.3296 (+6.2%) | 0.2470 \| 0.2418 (-2.1%) |
   | bare | 0.4246 \| 0.4313 (+1.6%) | 0.4190 \| 0.4129 (-1.5%) | 0.5728 \| 0.5616 (-2.0%) | 0.4112 \| 0.3988 (-3.0%) | 0.2904 \| 0.2678 (-7.8%) | 0.2272 \| 0.1966 (-13.5%) |
   | bare, smooth surface, laminar to turbulent | 0.3483 \| 0.3455 (-0.8%) | 0.3183 \| 0.3094 (-2.8%) | 0.4763 \| 0.4728 (-0.8%) | 0.3459 \| 0.3472 (+0.4%) | 0.2513 \| 0.2506 (-0.3%) | 0.1928 \| 0.1960 (+1.7%) |

   * *Launch guides.* RASAero II models two lugs and two rail guides whatever the file holds (manual p. 19 and 21), and charges a lug by its frontal area and a guide by its diameter times height, independent of the lug's length and bore (the same rocket with the lug half as long gives the same Cd to four digits at every Mach number). With the equal-area pair
     the single 7 mm lug of the simple rocket costs 0.225 of Cd in RASAero II at Mach 0.3 and 0.8 (0.451 before the exporter fix) and 0.340 at Mach 2, against 0.032 and 0.043 in Bowshock; the dual-parachute rocket's two rail guides cost 0.197 (Mach 0.3) and 0.210 (Mach 2) against 0.044 and 0.068 (0.050 and 0.068 before changelog 28)
     (OpenRocket's whole-rocket Cd of the simple rocket is 0.634). What is left is a model difference, an order of magnitude in the lug and a factor of 3-4 in the rail guides; neither program resolves the guide in the boundary layer, and no published drag of a rocket guide exists to decide
     (`ROADMAP.md`, *Open questions: aerodynamics*). *Since changelog 28 the guides are decided*: measured cylinders standing on a wall under a turbulent boundary layer (RAE TM Aero 1538, Mach 0.2-2.8) are 0.8-1.1 on the frontal area when as tall as the layer and 1.2-1.5 in the free stream, Bowshock's level and a third to a half of RASAero II's; the lug is still open (`docs/research/rail-guides.md`).
   * *Fin edges, thickness and friction.* The thin-fin and thick-fin rows differ by 0.375 (simple, 3 × 1.18 in × 0.079 in fins) and 0.509 (dual parachute) in RASAero II at Mach 0.3, against 0.047 and 0.170 in Bowshock; at Mach 2 by 0.418 and 0.527 against 0.251 and 0.258.
     RASAero II's thickness drag is about the frontal area of the fin edges at every Mach number (a blunt edge's stagnation or round-nose drag plus a trailing-edge base), Bowshock's is a fraction of it subsonically and 60 % of it at Mach 2; the trailing-edge base is now Hoerner's (ch. III, `C_DB = 0.135 / C_fB^(1/3)` on the base area)
     subsonically and Love's two-dimensional turbulent base pressure (NACA TN 3819) supersonically, and the leading edge is evaluated at the Mach number normal to it. In the other direction, Bowshock's drag of the 0.1 mm fins (flat-plate friction of each fin on its own chord with the roughness limit, Hoerner and Schlichting) is now 0.479 against
     RASAero II's 0.361 at Mach 0.3 (0.343 for Bowshock's bare body): RASAero II's value is only 0.020 above the bare body, far below the friction of three 1.2 in fins, so for a thin round or square fin it is not a flat-plate friction. (Bowshock's friction was the rocket's, at 2-3 times the chord's Reynolds number and 8-50 times its length, before the earlier supersonic rework.)
     The subscale rocket has no guides and NACA fins 3 mm thick and is where the programs agree best: Bowshock is -17 % (Mach 0.3) and -23 % (Mach 0.8) from RASAero II since entry 21 (-16 % and -12 % before it), whose Cd is +6 % and -12 % from OpenRocket's (Bowshock is -12 % and -33 % from OpenRocket's; it was -6 % and +7 % from RASAero II before the drag revision).
     (The Spaceport final's remaining -18 % to -32 % before entry 21, -27 % to -37 % at Mach 0.3-2 since, is its rail guides and, since entry 21, its airfoil fins, which RASAero II charges about twice flat-plate friction; the guides are one per 6.17 in stage, which RASAero II models as two: the exporter writes the equal-area pair, 0.439 × 0.484 in instead of 0.621 × 0.685 in.)
   * *Bare body.* With neither, Bowshock is within -2.5 % .. +0.5 % of RASAero II at Mach 0.3 and +0.6 % .. +6.0 % at Mach 0.8 (was +17 .. +23 % and +31 .. +41 %), -2.0 % .. +1.7 % at Mach 1.2, -3.0 % .. -0.3 % at Mach 2, **below** it by 5-8 % at Mach 3 and 11-14 % at Mach 4 (simple | dual). On RASAero II's default smooth surface with laminar-to-turbulent flow (`Aero::perfect_finish`, zero roughness)
     the same bare bodies read -4.2 % / -6.7 % at Mach 0.3, +6.1 % / -0.5 % at 0.8 and within ±2.3 % from Mach 1.2 to 4. Bowshock's subsonic body drag is friction (0.289 on the simple body at Mach 0.3) plus a base term of 0.055, growing to 0.085 at Mach 0.8: Hoerner's base law (ch. III: the base drag of a body falls as the friction drag arriving at the base rises, `docs/aero-changelog.md` step 1), where it used to be the Fleeman and Niskanen law
     `0.12 + 0.13 M²` (0.132 and 0.203; OpenRocket's is still that one). RASAero II's total is flat to Mach 0.8 and its base term is 0.05 on both bodies at Mach 0.3, which is Bowshock's. The data side with Hoerner's law: the Fleeman form was the largest error of Bowshock's coast drag in the scorecard flights (it is 65-77 % above Hoerner's for a fineness-37 body; the holdout apogee bias went from -9.3 % to -4.0 % with Hoerner's base drag alone and to +4.0 % over the whole drag revision, `docs/aero-changelog.md`).
     Above Mach 1 the base term is the Aeroprediction mean curve (0.225 / 0.145 / 0.090 / 0.065 at Mach 1.2 / 2 / 3 / 4 on the simple rocket; 4-16 % above Fleeman's `0.25/M`) against the turbulent base-pressure curves of Love, NACA TN 3819 that RASAero II follows, and the friction gap at Mach 3-4 comes from the roughness model: Bowshock's `1/(1 + 0.18 M^2)` factor on the roughness limit removes the roughness effect as the Mach number rises
     (rough/smooth 1.50 at Mach 1.2, 1.07 at Mach 4), RASAero II keeps about +40 % of it; which is closer to flight is an open question (`ROADMAP.md`; `docs/aero-changelog.md` step 8, not changed).
2. **The nose, with RASAero II as the third opinion: all three differ only through OpenRocket.** OpenRocket's code gives a tangent ogive almost no wave drag (0.0004 of Cd at Mach 2 against Bowshock's 0.061), so changing the simple rocket's nose to a cone changes OpenRocket's Cd by **+11.6 % at Mach 1.2 and +8.7 % at Mach 2**, Bowshock's by +0.4 % and -1.0 %
   and RASAero II's by +0.2 % and -0.6 %. Bowshock's ogive used to carry the drag of the cone of the same length; it is now computed from the exact Taylor-Maccoll cone (Taylor and Maccoll 1933; NACA Rep. 1135; Sims, NASA SP-3004) and the second-order shock-expansion method for the ogive (Syvertson and Dennis, NACA Rep. 1328),
   with Stoney's free-flight data (NASA TR R-100) in the transonic range, and agrees with RASAero II's nose term to ±0.008 of Cd at Mach 1.2-4 on all six rockets (the earlier supersonic rework, above; neither the drag nor the lift revision changed the nose drag, and the lift revision's nose lift on the cylinder is lift, not drag).
3. **CNα and CP.** At Mach 0.3 Bowshock's CNα is **+26 .. +35 % above** RASAero II's and the CP 0.13-0.46 cal aft of it on all six rockets (OpenRocket the same as RASAero II); before the lift revisions it was within +0.6 .. +1.9 % and 0.02 cal. Subsonically RASAero II and OpenRocket keep Barrowman's value to Mach 0.9 (their fin lift with the body's influence on the fin, `1 + τ`); Bowshock adds the lift the fin carries onto the body, Rep. 1307's `K_B(W)`: `(1 + τ)²` in the slender limit,
   with the fin's Prandtl-Glauert growth to Mach 0.9 (+33 .. +47 % and +0.18 .. +0.43 cal at Mach 0.8), the displacement lift of the long cylinders (about a point of CNα) and, for fin sets in tandem, the wing-tail vortex reduction of the aft set. Which is closer to measurement: the Basic Finner (Mach 0.7-0.97) has 16.5-18.8 per radian where Barrowman's factor gave 11.6-13.5, and the scorecard's holdout CNα rms z fell from 3.99 to 2.58 (Xcp 7.26 → 6.09) over the three lift entries, of which the carry-over is the largest subsonic part [INFERENCE: not scored alone in the changelog beyond the step-C numbers] (`docs/openrocket-comparison.md`, difference 2, has the evidence and its limit: no hobby-rocket CNα or CP is in the data).
   Above Mach 1 the fin lift is the finite-span linear theory of the planform (Malvestuto, Margolis and Ribner NACA TN 1860; Harmon and Jeffreys TN 2114; DATCOM 4.1.3.2), with the carry-over `K_B(W)` of Rep. 1307's Charts 4(a)/4(b) and 14 (slender-body `(1 + r/(r + s))²` where the report's criterion allows; this replaced the earlier own fit) and the fin CP from its chordwise loading. Bowshock's CNα (α = 0) against RASAero II's `CNalpha (0 to 4 deg)`, mean over the six rockets: +10.9 % at Mach 1.2 (+0.5 % .. +29 %), -4.1 % at Mach 2 (-14 % .. +14 %), -5.4 % and -4.8 % at Mach 3 and 4
   (-3.6 / -2.4 / -4.1 % before the lift revisions, -17 % and -21 % at Mach 3 and 4 before the supersonic rework), and against OpenRocket's 1.8-2 times: OpenRocket's supersonic fin slope is the one Bowshock used to have, OpenRocket and RASAero II differ by up to a factor 2.3 (Mach 2: 8.96 | 14.45 | 16.77 for OpenRocket | Bowshock | RASAero II, simple rocket; 11.36 | 23.08 | 25.63, two-stage).
   The transonic band is bridged by a quartic in the lift slope between Mach 0.9 and 1.05 (the first node of the lifting-surface table; linear and slender-body theory meet at Mach 1) and by a smootherstep in the CP (its values at Mach 0.95 / 1.0 / 1.05 against RASAero II's 13.9 / 15.9 / 18.0 for the simple rocket were not re-measured after the lift revision).
   **Where Bowshock is still off.** The average CP is aft of RASAero II's by 0.2-0.3 cal from Mach 0.3 to 1.2 and **forward** of it by 0.46 / 0.70 / 0.81 cal at Mach 2 / 3 / 4 (per rocket at Mach 2-4: -0.4 .. -1.3 cal on the four small rockets, -0.03 .. -0.63 cal on the Spaceport final and subscale rocket; it was +0.7 / +0.8 cal on those two at Mach ≥ 1.2 before the lift revisions).
   Against the Arcas data the CP was 6.1 % (short model) and 8.2 % (long) **forward** of the measurement after the lift revisions (2.8 % and 3.6 % before them) and is 3.0 % and 5.0 % after Moore's supersonic boat-tail loss (`docs/aero-changelog.md`, "Supersonic centre of pressure"; the Basic Finner family is still 0.2-0.4 cal forward). The residual of this table is the pre-boat-tail difference: the 0.46 / 0.70 / 0.81 cal above are the current model's, which includes that change, so the residual against RASAero II is Bowshock being too far forward, and RASAero II's more aft CP is the nearer to the data here. This reverses the earlier reading of this section (that the Arcas CP showed Bowshock was not too far aft): the changelog's reading is that the CP the own fit had been tuned to "was right for the wrong reason" and that the body-lift centroid, not the fin, is too far forward (`docs/aero-changelog.md`, Lift entry Steps 2 and 3; the displacement lift of the third entry moved the Arcas `x_cp` only 6.6 → 6.1 % and 8.7 → 8.2 %).
   RASAero II's fins are in addition cut back by the boundary layer (its effective fin is smaller than the drawn one, about 20 % in span on the subscale rocket, reconstructed from its output), which no published source defines and which is not modelled.
   **Body lift.** The nose's lift on the cylinder behind it is Syvertson and Dennis's (NACA Rep. 1328, eqs. C1-C5; faded in over Mach 1.0-1.4, from 1.5-3 before the lift revisions), with Moore's empirical afterbody increment below it (AP09, Fig. 3: 0 up to Mach 0.4, 0.25 at Mach 0.8), and the long cylinders carry Hoerner and Borst's displacement lift (`0.00015 (l/d)` per degree, ch. XIX eq. 8, Mach independent); the fin's body carry-over is Rep. 1307's (the own fit `β (r + s)/c_r` is gone, and with it the Mach-dependent fade it had). The nose's own potential slope stays 2 per radian at every Mach number: no published method gives it a Mach dependence (Syvertson and Dennis 1.6-2.0, Jorgensen's potential term is the slender-body value); the Arcas fins-off CNα is now +20 % high on average (21 % mean error, 11 % before), the price of the larger lift behind the nose, while the fins-on CNα improved (5.2 %).
   **Inside or outside Bowshock's own uncertainty?** The model-form uncertainty of `docs/aero-calibration.md` (per Mach band `tau`, fitted on the training registry, 84-100 % coverage in the 90 % band on training LOCO; the current bands have no holdout check, `docs/validation.md`) is, for Mach < 0.6 / 0.6-0.9 / 0.9-1.3 / 1.3-2.5 / 2.5-4: CNα 0.245 / 0.117 / 0.077 / 0.093 / 0.066 (log), CP 0.53 / 0.52 / 0.75 / 0.37 / 0.38 cal, zero-lift Cd 0.195 / 0.144 / 0.230 / 0.143 / 0.120. Against RASAero II, the subsonic CNα difference (+26 .. +35 % at Mach 0.3: 0.23-0.30 in log; +33 .. +47 % at Mach 0.8: 0.28-0.39) is **about one `tau` out below Mach 0.6 (0.245) and 2.4-3.3 `tau` out at Mach 0.6-0.9 (0.117)**; the CP differences (0.13-0.46 cal subsonically, 0.2-0.3 cal on average to Mach 1.2) are inside one `tau`, and at Mach 2-4 they are 0.46-0.81 cal on average against 0.37-0.38, **one to two `tau`, so this uncertainty alone cannot tell Bowshock's CP from RASAero II's there** (the Arcas data above do, and put Bowshock forward);
   the supersonic CNα differences at Mach 2 (-14 .. +13 %: 0.0-0.15 in log against 0.093) are inside it or at most 1.6 `tau` out (the four small rockets, -8 .. -14 %: 1.0-1.6 `tau`) and inside it on the other two; and the Cd differences (-17 .. -40 % at Mach 0.3-2: 0.18-0.51 in log against 0.14-0.22) are **1-3 `tau` out on all six rockets** (the subscale rocket was inside it at Mach 0.8 before entry 21), the launch-guide and fin-edge terms being the ones no published drag data decide (item 1). The interval is not in the app's results by default (`Dispersion::aero_model_form` is 0).
4. **Power-on drag.** RASAero II's nozzle credit (power-off minus power-on Cd, nozzle exit as Bowshock estimates it) is 0.0071 on the simple rocket at Mach 0.3, 0.0157 on the dual-parachute rocket and
   0.0020 on the two-stage, 0.005-0.043 at Mach 2 (RASAero II credits a tabulated base pressure coefficient, about 0.055 subsonically and 0.15 at Mach 1.2-2, from its output, times the exit area). Bowshock uses Moore and Hymer's modified Brazzel jet model (`docs/aero-changelog.md` step 2), **bounded below the data it was fitted to** (a98d087, "Power-on base drag: bounds outside the data"): its subsonic credit is 0.0372, 0.0331 and 0.0385 (5.2, 2.1 and 19 times RASAero II's; 0.0273, 0.0245 and 0.0282 before the base law of entry 20, which raised the subsonic base the jet removes), and at Mach 1.2 its power-on Cd is still above its power-off Cd, but by 0.10 (two-stage), 0.07 (simple and subscale), 0.03 (Spaceport final) and 0.015 (dual-parachute) where it was +0.51 / +0.16 / +0.28 / +0.18 / +0.08 before the bound;
   at Mach 2 the difference is within ±0.02 (power-on above power-off by 0.006-0.018 on the simple, two-stage, Spaceport final and subscale rockets, below it by 0.012 on the dual-parachute rocket), at Mach 3-4 a credit of 0.001-0.02 against RASAero II's 0.003-0.036. The residual excess at Mach 1.2 is the 1.5 times power-off aspiration the bound allows (Hoerner measured 1.4 at Mach 2, the Hermes flights +50 % at Mach 1.1), and the sea-level matched-nozzle condition of this table is a harness artefact at Mach 1.2 (a rocket flies there at altitude). It is a model difference, not an input error, and **neither program's side is measured**: the correlation's data (NASA TP-2005, cold jets) do not reach the moderate-thrust regime of these motors, no measurement contradicts the bound, and the only measured quantity touching it is the apogee of the scorecard flights, which moves by 2.7 points at most with the bound and not at all in the holdout mean error (`docs/aero-changelog.md`).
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
| body base drag | turbulent base pressure of bodies of revolution (Love, NACA TN 3819; Stoney R-100) | Hoerner's friction-dependent base drag subsonically, the Aeroprediction mean curve (0.225 at Mach 1.2 falling to 0.065 at Mach 4 on the simple body) supersonically | bare body -3 .. +6 % up to Mach 2 and -5 .. -14 % at Mach 3-4, friction included |
| skin friction | Prandtl-Schlichting turbulent flat plate with compressibility; roughness limit of the rough plate (Schlichting; Hoerner ch. 2) | Schlichting/Hoerner with the `1/(1 + 0.18 M^2)` roughness factor | 5-8 % at Mach 1.2-2 rising to 20-28 % at Mach 4-5 (open question) |
| fin lift | 3-D linear supersonic wing theory (Malvestuto, Margolis and Ribner NACA TN 1860 / Rep. 1041; Harmon and Jeffreys TN 2114; DATCOM) | the same problem solved by the Mach-box method for the planform | ±4 % in CLα, 0.03 chord in CP on the same geometry |
| body-fin interference | slender-body wing-body theory (Spreiter NACA Rep. 962; Pitts, Nielsen and Kaattari NACA Rep. 1307) | `K_W(B) + K_B(W)` of Rep. 1307: `(1 + tau)^2` subsonically, the carry-over of Charts 4(a)/4(b) and 14 supersonically, wing-tail interference for fin sets in tandem | RASAero II's subsonic `1 + tau` is Bowshock's `K_W(B)` alone: Bowshock +26 .. +35 % in CNα at Mach 0.3 (the data side with Bowshock); none in the total at Mach 1.2; RASAero II's cut-back fin is smaller |
| nose and body normal force | slender-body theory with the nose-body charts of NACA Rep. 1307 / DATCOM Sec. 4.2 | slender-body 2, Mach independent, plus the lift of the cylinder behind the nose (Syvertson and Dennis from Mach 1.0-1.4, Moore's afterbody increment below) and the boundary-layer displacement lift of long cylinders (Hoerner and Borst, all Mach) | CNα -14 .. +13 % at Mach 2-4, CP 0.4-1.3 cal forward on the four small rockets (the Arcas data put Bowshock's CP forward too) |
| viscous crossflow lift | Allen and Perkins crossflow analogy with Jorgensen's `Cd_n(M_n, Re_n)` (NASA TN D-7228, TR R-474) | the same, digitised from R-474 | the supercritical band of RASAero II against Bowshock's subcritical 25 mm bodies |
| fin wave drag | Ackeret linear theory (Ackeret 1925; Liepmann and Roshko; Hilton 1951) | Ackeret for sharp and NACA-type sections, none for plates | blunt-edge sections (Hoerner) |
| fin leading edge and trailing edge | cylinder in crossflow at the normal Mach number (Hoerner ch. III and XVI); blunt-trailing-edge base pressure (Hoerner III, Love TN 3819) | the same; Square keeps its stagnation edge | RASAero II doubles a square edge (no published source found) |
| fin friction | flat plate on the chord's Reynolds number (Hoerner) | the same | RASAero II adds the buried root as "fin interference"; no published source found (Hoerner's junction drag is negative for thin fins), not included |
| launch lug and rail guide | none: measured cylinders on a wall under a turbulent boundary layer (RAE TM Aero 1538, Mach 0.2-2.8) are 0.1-1.3 on the frontal area, a third to a half of its rail guide; no clean lug measurement exists | Darcy-Weisbach lug; the measured cylinder in the boundary layer (Gaudet & Winter) | the guide: decided for Bowshock (changelog 28); the lug: open |

## The RASAero II file, and driving the program

`.CDX1` is XML in inches (the sample `AeroPac104KStageOne&Two-2.CDX1` of RASAero II's own folder, and files it saved, give every element name and string; the unit tests of `cdx1` pin the
element structure of that example). Two things worth knowing about the program: it keeps a file open after failing to read it (a second try of the same name reports a sharing violation, so a
bad file needs a new name), and the power-on drag needs a simulation (a motor of its own database) in the file even for Aero Plots.
The exporter writes the launch lug and rail guide of a tube as the equal-area pair (Method); with it the single 7 mm lug of the simple rocket costs 0.225 of Cd in RASAero II, as two lugs of the same total frontal area do, where one lug written with its own dimensions cost 0.451 (RASAero II charges two).
Driving it for the comparison: `tools/compare-rasaero/drive.sh` opens each file (File > Open), clicks *Aero Plots* (and *Sustainer+Booster* for a staged rocket), and writes the CSV
(File > Export > To CSV File); it checks that RASAero II is the front application before every click and stops otherwise.
