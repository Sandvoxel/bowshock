# AEDC-TR-75-125 (Gomillion 1976) Test 1: Martin Generalized Research Model, body B4 alone and with twelve tail fins, Mach 0.80-1.30

**Split:** training

## Source

G. R. Gomillion, "A Compilation of Static Stability and Fin Loads Data for Slender Body Missile Models With and Without Tail Fins and Wings", AEDC-TR-75-125 / AFATL-TR-76-23, March 1976, approved for public release. Narrative and figures: Volume I (DTIC ADB010053); tabulated data: Volume II (DTIC ADB010054, <https://archive.org/download/DTIC_ADB010054/DTIC_ADB010054.pdf>, Appendix A = Test 1, PDF pages 8-143). The same report as `aedc-tr-75-125-grm-tests-3-4`, whose notes say Tests 1 and 2 "are not in this folder". Test 1 analysis in the original: Smith & German, AEDC-TR-71-74.

## Split assignment

Training, **labelled as the data that decide the fin-body interference term** (`docs/research/fin-interference.md`). The configuration is a report already assigned (AEDC-TR-75-125: training, stratum static stability/supersonic only, 4th); the rule keeps every configuration of one report on one side, so the Test 1 and Test 2 configurations go to training as well. The model was not run on these rows before they were entered.

## Measurement

AEDC Aerodynamic Wind Tunnel 4T, perforated-wall transonic tunnel, December 1970, Mach 0.80-1.30, nominal Reynolds number 2.3e6 per foot (7.5e6 per metre), sting-mounted six-component balance, cruciform fins undeflected, roll 0. **The details of fixing transition are unknown** (Vol I section 3.2): no grit or trip is documented for Test 1, so the boundary layer is probably natural over the nose and part of the body (the model's base is the only place the report says what was done: two base pressures averaged to give CAF = CA - CAB). The Test 2 grit strips (1/8 in No. 60, on the lee side of the body only) are not in this folder. Stated maximum uncertainties (Vol I Table 2): CA +-0.014, Mach +-0.005 below 0.95 and +-0.010 above.

Body B4 (Vol I Fig. 3): 35.625 in long, 3.75 in diameter, 2.5-calibre tangent-ogive nose 9.375 in, flat base. Fins (Fig. 6): rectangular, trapezoidal and delta planforms, aspect ratios 0.25-1.0 on the exposed area, root chords 1.9-10 in, thickness 0.125-0.25 in (t/c at the root 2.5-6.7 %), a modified double wedge with 0.015 in radiused edges and wedge lengths printed (Fig. 6, `A` and `B`), trailing edge in the plane of the base, three families of thickness (F1x 0.14-0.187 in, F2x 0.125 in, F3x 0.25 in). Twelve fin planforms were tested on B4 (F11, F12, F13, F16, F21, F22, F23, F31, F32, F33, F34, F35) and B4 alone (B4W0F0, parts 196-202 at Reynolds number 2.3e6 per foot).

## What is registered

* `CA_nobase`: the report's **CAF**, the forebody axial force on `pi d^2/4` with the base-pressure force (two base taps) removed, at alpha = 0, for Mach 0.80, 0.85, 0.92, 0.98, 1.10, 1.20, 1.30 (the intermediate Mach numbers 0.94, 0.96, 1.05 exist for some fins and are not registered). 91 rows: 7 for the body alone, 84 for the fins, of which 10 have only the first row (their sweep never returns to alpha 0: `use=reference`, 81 scored).
* **Reading.** Each tabulated page is one run: alpha is swept from about 0 (first row, point 1) through 30 degrees and back (last row, alpha 0 again). Both rows are alpha = 0 measurements; the last differs from the first by -0.04 to +0.08 in CAF (mean first-minus-last +0.024, rms 0.032, the first row the higher in 68 of the 74 fin pairs; the body alone has the same hysteresis: early rows minus last row +0.027 on average, -0.001 to +0.068); because it is the same for the body and the fins it cancels in a fin increment taken between like rows. The value registered is the **mean of the two**, its uncertainty `sqrt(0.010^2 + (difference/2)^2)`; for the body alone the first-sweep value is the mean of the four rows at |alpha| <= 2.1 degrees (CAF changes by about 0.003 over that range) and the last row. Every row was read off the page image at 150-170 dpi, the identity CAF = CA - CAB checked on each row that was legible enough (all that were), the Mach number of each page read from its header (the dot-matrix 8 prints as 6 or u; the Mach numbers are those of the report's Table 7, the order of the part numbers, and the rise of CAF with Mach; the pages of F35 are not in Mach order in the PDF). Part numbers and PDF pages are in the notes of every row and in `raw.csv` (first and last row as read).
* **Not registered:** the other Mach numbers; the Reynolds-number parts (205-207, 210-219); the B2 and B5 bodies alone; every angle of attack other than 0; Test 2 (body B3, a Reynolds-number study with a transition strip: kept for a later folder); Tests 6-7 (NSRDC 7x10, no CA in Test 6).

## Uncertainty

The report's quoted maximum (+-0.014) is smaller than the scatter between the first and last row of the same part (RMS 0.03): the uncertainty above is the floor 0.010 combined with half that difference, i.e. a row-level repeatability the report does not state. Systematic differences (sting, base cavity, perforated-wall tunnel, unknown transition, a fin-body gap of 0.015 in) are not in it. **The fin increment (fin-on minus the body alone on the same tunnel run) is the quantity this folder is for; a bias common to the body and the fins cancels in it.**

## Geometry (see `geometry.toml`)

Fin and body dimensions printed (Vol I Figs. 3 and 6). Judgement calls: the section is `Hexagonal` with a wedge fraction `(A + B)/2/CR` from the printed wedge lengths; the thickness is the root value over the whole span (the report states only that); the sting (diameter not dimensioned), the base cavity and the gap between the root chord and the body are not modelled; the fins are flush with the base plane (printed).
