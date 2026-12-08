# AEDC-TR-75-125 (Gomillion 1976): Martin Generalized Research Model, tail-fin and body-alone static stability, Tests 3 and 4, Mach 2.36-4.63

**Split:** training

## Source

* G. R. Gomillion, "A Compilation of Static Stability and Fin Loads Data for Slender Body Missile Models With and Without Tail Fins and Wings", AEDC-TR-75-125 / AFATL-TR-76-23, Arnold Engineering Development Center (ARO, Inc.), March 1976, approved for public release. Five volumes. Used: **Volume I** (narrative, Figs. 3 and 6, Tables 1 and 9-10, Nomenclature), DTIC ADB010053, <https://archive.org/details/DTIC_ADB010053>; **Volume II** (the tabulated data, Appendix C = Test 3, Appendix D = Test 4), DTIC ADB010054, <https://archive.org/details/DTIC_ADB010054> (PDF <https://archive.org/download/DTIC_ADB010054/DTIC_ADB010054.pdf>).
* Test 3 (March 1968) and Test 4 (April 1970): NASA Langley Research Center Unitary Plan Wind Tunnel (UPWT), Mach 2.36, 2.86, 3.95, 4.63, Re = 3.0e6 per ft (2.9 for Test 3 part 51, 3.2 for parts 53 and 54), sting-mounted six-component internal strain-gage balance, transition fixed with a No. 40 sand strip 1.2 in aft of the nose and 0.4 in aft of the fin leading edges, alpha corrected for tunnel flow angularity (Vol I sections 3.4, 3.5). **Measured wind-tunnel data; no theory or computed values are used.**
* Model: Martin Marietta "generalized research model": tangent-ogive cylinders of 3.750 in diameter and 37.5 in length (B1: nose 3 cal, B2: nose 2.5 cal), four cruciform trailing-edge-flush tail fins F33 (rectangular), F34 (taper 0.5) and F35 (delta), all of the same exposed span 4.395 in (AR 1.0 on the exposed planform), modified-double-wedge section, 0.250 in root thickness (Vol I Fig. 6).

## What is registered (`data.csv`)

Variants (`vehicle=`): `b2_f33`, `b2_f34`, `b2_f35` (Test 4, body B2), `b1_f33`, `b1_f34`, `b1_f35` and `b1_alone` (Test 3, body B1; `b1_alone` is the body without fins, B1W0F0). Per tabulated part (one configuration at one Mach number, roll and fin setting; each part is one page of Vol II, "PART" in the page header) three rows at `alpha_deg = 0`:

* `CNa` per radian on pi d^2/4 (the report's S, d = 3.750 in).
* `Xcp_cal`, calibers from the nose tip: the report's moment reference point (MRP) is on the axis at 50 percent of the body length, 18.750 in = 5.000 cal (Nomenclature, CLM; Fig. 3). The report's `XCP` = CLM/CN in calibers from the MRP, negative aft (a fin-stabilised model has XCP about -1 to -2.5; the body alone has a positive XCP, centre of pressure ahead of the MRP). `Xcp_cal = 5.000 - dCLM/dCN`, the **incremental** centre of pressure from the two slopes (free of the zero offsets of CN and CLM that the tunnel flow angularity leaves; the offsets are 0.01-0.08 in CN and move the printed CLM/CN at alpha = 4 deg by about 0.1 cal against the slope ratio, e.g. Test 4 part 2: -2.09 printed at alpha 4.2 against -2.19 from the slopes).
* `CA_nobase` = the report's `CAF` = CA - CAB, the forebody axial force with the base-pressure force removed (CAB = (p_inf - p_b)/q on S, p_b the mean of two base taps, Test 3 the model cavity pressure; Vol I sections 3.4, 3.5 and Nomenclature), averaged over the rows at |alpha| <= 1.4 deg (three rows per part, spread 0.001-0.004, 0.007 for one part). The area S includes the sting cross-section, whose diameter is not dimensioned; the model cavity/sting and base are not represented in Bowshock. It contains the fin drag.

Counts: 96 rows = 32 parts x 3; 84 scored, 12 `use=reference`.

### How the numbers were obtained

* Rows of Vol II were read from the rendered pages (dot-matrix line-printer scan, 1038 x 733 px per page, 17 rows per part). For each part the rows with alpha from about -4.2 to +6.5 deg were transcribed (`raw.csv`; columns alpha, CN, CLM, CAF, XCP). The page prints XCP = CLM/CN as an independent column, so every transcribed row is checked with CLM = XCP * CN (all rows agree to the printed digits; rows that disagreed were re-read or dropped, 1 row of Test 4 part 14 dropped).
* `CNa`: quadratic least-squares fit of CN(alpha) = c0 + c1 alpha + c2 alpha^2 over those 7-8 rows; `CNa = c1 * 180/pi` (the linear coefficient is the slope at alpha = 0 and the quadratic term removes the curvature bias of a plain secant). `Xcp_cal = 5 - m1/c1` with m1 the linear coefficient of the same fit of CLM.
* **Uncertainty (`uncertainty` column):** the report states none for Tests 3 and 4 (Vol I section 3.1: "not available for all the tests"; Tables 2-6 give only Tests 1, 2 and 6). The column is the digitising/fit uncertainty: the standard error of the fit coefficient combined in quadrature with the difference to a linear fit over |alpha| <= 4.5 deg (the model-form difference), 0.04-0.11 in `CNa` (0.4-1.3 percent) and 0.01-0.05 cal in `Xcp_cal`; for Xcp the difference to a third estimate (see below) is also included. `u_stated=` carries the plain fit standard error; the registry floors (3 percent of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of `CA_nobase`) apply at scoring time. The tunnel's own repeatability (Mach number, balance) is not quantified by the report; the four comparisons of the same fin/body/Mach at roll 0 against roll -90 deg (Test 4 F34, four Mach numbers) differ by 1.3 to 2.2 percent in `CNa` and 0.01-0.03 cal in `Xcp_cal`, which is a measure of the real scatter.
* Third estimate for `Xcp_cal`: the quantities XCP(alpha) = (M0 + m alpha)/(N0 + n alpha) satisfy XCP * alpha = v + w alpha - u * XCP, a linear regression on the XCP column and alpha alone whose coefficient w is the incremental centre of pressure. It uses no CN or CLM digits. For the sixteen Test 4 parts it reproduces the `Xcp_cal` of the quadratic fit to 0.00-0.04 cal (mean 0.013) and is quoted in each `Xcp_cal` note.

## Test 3 print quality (read this before trusting Test 3 rows)

The Test 3 pages of Vol II are much worse than the Test 4 pages: the CN and CLM columns are smeared and many digits are illegible (the archive text layer is garbage; the embedded page image is 1038 x 733 px). Test 4 is crisp. For Test 3 the XCP and CAF columns and alpha are legible; the CN and CLM digits were recovered row by row from the legible fragments plus CLM = XCP * CN, with the requirement that the CN column is smooth in alpha (successive slopes within about 10 percent). Rows that could not be recovered were left out or entered as `nan` (`raw.csv`). Consequences: Test 3 `CNa` carries an extra 1.5 percent in quadrature (4 percent more for the body alone, whose CN(alpha) is strongly nonlinear) and `Xcp_cal` an extra 0.03 cal; for the body alone the quadratic-fit `Xcp_cal` and the XCP-column estimate differ by 0.1-0.3 cal (the incremental CP of a nearly neutral body from CLM/CN at small CN) and that difference is in the uncertainty. Test 3 part 22 (B1W0F35 at Mach 2.86) has two rows (alpha -3.73, -2.17) reconstructed with lower confidence; omitting them changes `CNa` by less than 1 percent.

## `use=reference` rows and omissions

* **Roll -90 deg of Test 4 F34** (parts 3, 4, 6, 9; Mach 2.36, 2.86, 3.95, 4.63): `use=reference`. The model's fin lift for four evenly spaced fins does not depend on the roll angle; the report's roll-0 and roll -90 rows differ by up to 2.2 percent in `CNa`, so only roll 0 is scored. The roll -90 deg (plus-fin plane normal to the pitch plane) rows are kept for the record.
* **Not transcribed** (data exist in Vol II, not used): the roll 45 deg parts of Test 3 (parts 20, 21, 23, 26, 52, 53, 55, 58, 60, 61, 63, 66); all parts with deflected fins (DEL = 20 or -20 deg: Test 3 parts 27-50 and 75-82; Test 4 parts 18-30 and 34-45, the latter the only parts of F31, F32, F36); the wing-body and wing-body-tail configurations (Test 3 parts 67-74 B1W1F34, parts 83-92 B1W1F0, wing at `L = 15.42` in: a wing on the body is not a tail-fin rocket); the plot-only Figs. 24-29 of Vol I (coarse, symbols every fifth point). Test 1 and Test 2 (Mach 0.8-1.3, AEDC 4T, body B4 and many fins) are the transonic sets of this report and are not in this folder.
* Fins F31, F32, F36 (Test 4, AR 0.25) are not scored because the tabulated parts exist only with 20 deg deflection of fins 1 and 3.

## Geometry (see `geometry.toml`)

Body and fin dimensions are printed (Vol I Fig. 3 and Fig. 6). Judgement calls: (i) the section is a "modified double wedge": hexagonal with a wedge fraction (A + B)/2/CR from Fig. 6 (0.361, 0.286, 0.183), thickness 0.250 in at the root, taken uniform along the span because the tip thickness is not given; (ii) fins are flush with the base plane (printed), the 0.015 in fin-body gap is ignored; (iii) the sting (diameter not dimensioned) and the cavity are not modelled; the base is a flat disc of 3.750 in diameter in the model, in the tunnel an annulus around the sting, which is why only the base-pressure-removed `CA_nobase` is registered (and not `CD0`).

## Definitions

* CN = normal force / (q S), CLM = pitching moment / (q S d) about the MRP (nose-up positive), CA = axial force / (q S), S = pi d^2/4 = 0.07670 ft^2, d = 3.750 in, all in the non-rolling body-axis system; alpha is the model angle of attack in deg; `alpha_deg = 0` in `data.csv` is the evaluation point of the slopes. Zero angle of attack carries a small flow-angularity offset (CN about -0.01 to -0.07) that the report corrected for in Tests 3 and 4 by the model orientation; the fits keep a free intercept.
* `reynolds` = Re per metre from the report's Re per foot (3.0e6 per ft = 9.84e6 per m).

## Split assignment

Assigned by the rule in docs/validation.md ("The split"), from the report number, the quantity and the Mach range alone, before the model was evaluated on this configuration: stratum static stability/supersonic only, 4th (DTIC ADB010053): training.
