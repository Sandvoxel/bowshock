# NASA TN D-1786 (Brown & Putnam 1963): static aerodynamics of the 1/12.4-scale Trailblazer II three-stage rocket with three first-stage fin sets, M = 0.16-0.21

**Split:** holdout

## Registry notes

* Wind-tunnel data (Langley low-turbulence pressure tunnel, 3 x 7.5 ft, sting-mounted 1/12.4 model with dummy auxiliary motors, lugs and a fixed transition strip, power-off), report NASA TN D-1786 (NTRS 19630005431). Fins: yes (4 first-stage + 4 second-stage fins). All rows subsonic (M 0.156 to 0.205), `reynolds` converted from per foot (7.06e6 to 9.01e6) to per metre. The report has no tables: every value is read from a plot (see the digitiser's notes below).
* Variants (rows carry `vehicle=`): `fs12_a15` (12 sq ft, A = 1.5; two runs, fig. 6 at M 0.205 / Re 7.06e6 per ft and fig. 7 at M 0.156 / 9.01e6, both kept), `fs10_a15` (10 sq ft, fig. 8), `fs10_a0985` (10 sq ft, tips clipped, fig. 9).
* `CNa` (per radian, first-stage cross-section 2.501 in diameter): the least-squares slope of the digitised CN(alpha) over alpha = -4 to +4 deg with intercept (the digitiser's fit; CN(0) = 0.10 to 0.19 from the asymmetric aux motors is the intercept), evaluated at `alpha_deg = 0`. The report gives no slopes. The second fit (-4 to +12 deg; convex CN so a different slope) is kept as `use=reference` rows with `alpha_deg = 4`, so the same data are not counted twice.
* `Xcp_cal` (calibres of 2.501 in from the nose tip): (a) the three aerodynamic-centre stations PRINTED in the text (p.5; 39, 38.10, 36.95 in, i.e. the dCm/dCN slope at small alpha, attributed to the fig. 7 run for the 12-sq-ft set), `alpha_deg = 0`; (b) the digitised fig. 10 centre-of-pressure curve at the digitised alpha nearest 4, 8 and 12 deg for the four runs (`alpha_deg` 4, 8, 12): the linear range of CN (the A = 1.5 sets pitch up from ~14 deg, A = 0.985 from ~16 deg; below 4 deg the cp ratio of two near-zero quantities is noisy, uncertainty 0.15-0.4 cal, left in `raw.csv`).
* `CA_nobase`: the axial-force coefficient CA at alpha ~ 0 (balance accuracy +-0.01; the report adjusts axial force to free-stream static pressure at the base, so the base is removed) from fig. 6b-9b, all `use=reference`: the model carries two auxiliary rocket motors (cylinder-and-cone bodies about 9 in long, roughly 20 % extra frontal area) and two lugs that have no Bowshock representation, which adds an unquantified amount of drag; the digitiser's `CD0` rows (fig. 6a-9a, CD at alpha ~ 0) are 0.003-0.013 above these and are not duplicated. The owner may re-tag them if they should be scored.
* **Uncertainty:** the report's balance accuracies (CN +-0.1 propagated into the slope: 0.9 on the 4 deg slope, i.e. ~3.6 %; CA +-0.01) plus digitising, with the registry floors (3 % of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of drag). The 12-sq-ft pair differs in Mach and Reynolds only and agrees within 1 % in `CNa`.
* Checks against the PDF text: the printed moment point (station 34.555 in), S = 0.03416 ft^2, fin dimensions and the aerodynamic-centre stations were compared with `19630005431.txt`; reference area is the first-stage area, so `CNa` is large (~25 per rad on 2.50 in).
* Geometry gaps: see the comments of `geometry.toml` (two aux motors and lugs, transition strip, sting; the spherical-tip + 17 deg cone nose is a blunted cone; second-stage single-wedge blunt-TE fins mapped to a double wedge; hexagonal fraction/thickness are averages over the span; first-stage aft end and fin station scaled from fig. 3, +-0.3 in; second and third fin-set stations assumed at the same root trailing edge). The velocity package (1.935 in) is larger than the second stage (1.215 in), hence the inverse cone.

## Split assignment

Report NTRS 19630005431; category A, 1st of 10 sorted reports: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NASA TN D-1786 (Trailblazer II, low subsonic, three fin sets)

## Citation
Brown, Clarence A., Jr., and Putnam, Lawrence E.: *Static Aerodynamic Characteristics of a Three-Stage Rocket Vehicle Having Various Fin Configurations at Low Subsonic Mach Numbers and Angles of Attack up to 28 deg.* NASA Technical Note D-1786, National Aeronautics and Space Administration, Langley Research Center, Langley Station, Hampton, Va. (Washington), April 1963.
URL: https://ntrs.nasa.gov/citations/19630005431 (NTRS ID 19630005431). Local copy: /tmp/aero-data/_pdf/19630005431.pdf (27 PDF pages; PDF page = report page + 1).
**Measured data: wind tunnel (sting-mounted 1/12.4-scale model).** No model/code data used.

## Tables/figures and PDF pages used
- Text: PDF pp. 3-7 (report pp. 2-6): scale, fin sets, Mach/Re, accuracy, corrections, results, printed static margins / aerodynamic-centre stations.
- Fig. 3 (PDF p.12): two-view drawing with station dimensions; fig. 4 (PDF p.13): first-stage fins; fig. 5 (PDF p.14): second-stage fins, first-stage adapter, auxiliary motor. Geometry from these, see geometry.md ([P] printed vs [S] scaled).
- Fig. 6 (M=0.205, R=7.06e6, 12-sq-ft A=1.5 fins): (a) CL, CD vs alpha PDF p.15; (b) Cm, CA, CN vs alpha PDF p.16.
- Fig. 7 (M=0.156, R=9.01e6, 12-sq-ft A=1.5): (a) PDF p.17; (b) PDF p.18.
- Fig. 8 (M=0.161, R=9.00e6, 10-sq-ft A=1.5): (a) PDF p.19; (b) PDF p.20.
- Fig. 9 (M=0.159, R=8.88e6, 10-sq-ft A=0.985): (a) PDF p.21; (b) PDF p.22.
- Fig. 10 (PDF p.23): centre-of-pressure station (inches from nose) vs alpha, all four runs.
- Fig. 11 (PDF pp.24-27, lateral Cl, Cn, CY at beta=0) not digitised (sideslip = 0 only; not requested).
No tables of numerical data exist in the report; all coefficient data are plotted symbols. Printed numbers used: moment point, S, d, fin dimensions, static margins/aerodynamic-centre stations (text p.5, PDF p.6).

## Test conditions (stated by report)
Langley low-turbulence pressure tunnel, 3 x 7.5 ft test section, air, stagnation pressure ~120 and ~72 psia, M ~0.2 (0.156-0.205 actual, see figure captions), R = 7.06e6 to 9.01e6 **per foot**, alpha about -4 to 28.5 deg, beta = 0, fin cant 0. Internal six-component strain-gage balance, sting support. Fixed transition (0.1-in carborundum strip 1.28 in aft of the nose). Fins of first stage aligned with vertical/horizontal planes; aux motors upper-left/lower-right from rear.
Stated corrections: **axial force adjusted to free-stream static pressure at the model base (i.e. base pressure drag removed; CA and CD exclude base drag)**; jet-boundary and blockage corrections applied (refs 5-7); alpha corrected for sting/balance deflection. Dummy aux motors/lugs/roughness included (power-off).
Stated accuracy (based on balance accuracy; PDF p.5): CN +-0.1, CA +-0.01, Cm +-0.2, Cl +-0.02, Cn +-0.08, CY +-0.1, M +-0.001, alpha +-0.1 deg. These are used as the 1-sigma uncertainty in data.csv (dominant); digitising errors are added in quadrature.

## Digitising
- Method: pages rendered at 4x (pypdfium2, 3012 x 2236 px). Plot symbols (circles, r~9 px) located with a ring-correlation detector evaluated at the 17 alpha columns of each curve, then every point inspected on overlays; 4 mis-located points (fig. 6a alpha~22 two overlapping symbols, fig. 7a CD at alpha 28, fig. 8a CL at alpha 4 hidden by the label box) and 6 fig. 10 symbols (overlapping circle/square/triangle) were re-centred by eye on zoomed crops. Fig. 10 symbols (circle/square/diamond/triangle) located by normalised cross-correlation with the legend symbols, corrected by hand where markers overlap.
- Calibration: printed grid lines (found from the row/column darkness profile; 1 deg per grid line in alpha; 0.1 per line CD, 0.5 CL/CN, 1 Cm, 0.05 CA, 0.05 station on fig. 10), anchored to the printed tick labels (integer grid-line index checked against the nice step per line). Second pass: converted values re-projected onto the page images (red dots inside every symbol) for figs. 6 and 8.
- Points: 4 runs x 17 alpha x (CN, Cm, CA from the (b) plots + CD from the (a) plots; CL also digitised but not exported) = 340 points; fig. 10: 4 series x 16 points (no symbols between alpha ~ -2 and 2) = 64 points. 351 rows in data.csv (incl. 8 CNa fits, 4 CD0, 3 printed aerodynamic-centre rows).
- Digitising error (1 sigma): centre-finding +-1-2 px at 4x = CN +-0.03, Cm +-0.06, CA +-0.003, CD +-0.006, fig. 10 station +-0.02 in (+-0.008 d), i.e. about +-0.2 % of axis span. Alpha +-0.15 deg (a-plot vs b-plot symbol x-registration differs by up to 0.34 deg, mean 0.07; CSV alpha = mean of the CN, CA, Cm and CD digitised positions).
- Independent consistency checks: digitised CD (a-plots) vs CA cos a + CN sin a from the (b) plots: rms 0.013, max 0.034 over 68 points; Xcp from fig. 10 vs xcg - Cm d/CN from the digitised Cm and CN: rms 0.05 in, max 0.10 in for alpha >= 4 deg (52 points). Digitised slopes dCm/dCN over alpha -4..4: 12-sq-ft -1.72 d, 10-sq-ft A=1.5 -1.40 d, A=0.985 -0.91 d versus printed -1.8 d, -1.417 d, -0.9576 d.

## Derived entries (flagged)
- CNa: least-squares slope of digitised CN vs alpha (rad), two ranges: alpha = -4..+4 deg (5 pts, near-zero-alpha slope: 25.7, 25.7, 22.8, 19.6 per rad for the four runs in the order fig. 6, 7, 8, 9) and -4..+12 deg (9 pts, CN is slightly convex: 28.3, 28.7, 25.6, 23.3 per rad). The report gives no slopes. Uncertainty from +-0.1 CN balance accuracy propagated to the slope. CN has a nonzero offset at alpha = 0 (0.12-0.19) attributed by the authors to asymmetry (aux motors); included as intercept. Reference area S is the first-stage cross-section, which is why CNa (per rad) is large.
- CD0: digitised CD at alpha ~ 0 (CD minimum is near alpha 0; not strictly zero-lift because CN(0) != 0). Base pressure drag excluded (axial force adjusted to free-stream base pressure).
- Xcp_cal_from_nose (fig. 10): station/2.501. Uncertainty given is the balance-accuracy propagation (large at small alpha); at alpha >= 8 deg about +-0.02..0.04 d. Printed aerodynamic-centre rows: 39 in (-1.8 d; 12-sq-ft; Re/M not specified in text, fig. 7 assumed), 38.10 in (10-sq-ft A=1.5), 36.95 in (A=0.985).

## Caveats
- Plotted data only; Mach numbers differ between runs (0.156-0.205), so Re and Mach effects on the 12-sq-ft fin are slightly confounded (fig. 6 vs 7: authors find very little effect).
- All Re values are **per foot**; model length 4.16 ft -> Re_L ~ 2.9e7 to 3.7e7.
- Sting and balance interference not quantified in the report; aux motors, lugs and a fixed-transition strip are part of the model. Static margin text signs: the report's "-1.8 d" etc. mean aerodynamic centre aft of the c.g.
- Fin stall / pitch-up beyond alpha ~14 deg (16 deg for A=0.985); CN, Cm non-linear thereafter.
- First-stage aft-end and fin station positions are read from the small-scale drawing (+-0.3 in); the other two fin sets' stations are assumed.
- The 12-sq-ft "Xcp" curve in fig. 10 contains two runs (circle R=7.06e6, square R=9.01e6) which nearly coincide; only the circle series is attached to the Fig. 6 run and the square series to fig. 7.
