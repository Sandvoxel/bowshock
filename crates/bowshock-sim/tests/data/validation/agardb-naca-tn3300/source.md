# NACA TN 3300 (Bromm 1954): AGARD Calibration Model B, 60 degree delta wing-body, Mach 1.62-2.41

**Split:** training

## Registry notes

* Report: NACA TN 3300 (NTRS 19930084038), wind tunnel (Langley 9-inch supersonic tunnel), sting-mounted with a windshield 0.5 d in diameter ("borders on the critical" for support interference, not quantified). Mach 1.62, 1.94, 2.41, Re about 3.0e6 on the body length of 6.8 in; `reynolds` = 3.0e6 / 0.17272 m = 1.74e7 per metre. The digitiser wrote the Reynolds number per body length in the raw file; it is converted. Each Mach number was tested clean (natural transition, probably transitional at this Re) and with fixed transition (trip strips); both are rows, tagged `transition=clean|fixed`.
* Model: a WING-body (one delta wing, 2 panels) of 60 degrees leading-edge sweep and zero tip chord, represented as a fin pair `angles_deg = [90, 270]` with the exposed panel dimensions (see `geometry.toml`). All data are on the body cross-section pi d^2/4 (d = 0.8 in); the digitiser converted the report's wing-area coefficients with S_wing/S_ref = 8.820 (S_wing = 0.5 x 3.2 x 2.771 in^2, the total wing area including the part inside the body).
* `CNa` (alpha = 0, the slope as plotted in Fig. 4, fit range not stated): `(CL_alpha x 57.2958 + CDmin) x 8.820`, per radian on body area. Cross-check I did on `raw.csv`: the slope of the tabulated CN at alpha -2..2 degrees gives 22.0, 19.3, 16.0 per rad at M 1.62, 1.94, 2.41 (clean), against 22.5, 19.6, 16.7 from Fig. 4: consistent to 2-4 % (the M 2.41 CN curve is curved at negative alpha).
* `Xcp_cal` (alpha = 0): Fig. 5 as plotted, calibres of d from the nose tip (the moment reference of the report is 5.94 d). The centre of pressure of the wing-body is 5.4-5.7 d.
* `CA_nobase`: `CDmin` of Fig. 4 = zero lift, drag reduced to zero base drag (base pressure at free-stream static, measured with 4 annulus probes) x 8.820. CDmin is the minimum of the drag polar, used as zero lift because CL(alpha=0) is about 0 (|CL| < 0.003); the tabulated CD at alpha = 0 (e.g. 0.2316 at M 1.62 clean) is within the uncertainty of CDmin (0.2258).
* `CD0` (with base): CDmin + CDb x 8.820, where CDb was measured in a separate test (alpha = 0, hollow vented sting of 0.375 d, 3.6 d long, sting effects "negligible") from the annulus base pressure. Note the annulus of that test excludes the sting hole (0.14 of the base area); Bowshock's base force acts on the whole base: a possible systematic of about 0.02-0.03 in `CD0`, left as it is.
* `use=reference`: the FIXED-transition drag rows (`CA_nobase` and `CD0`, M 1.62-2.41): the trip strips (3/16 in wide, 0.02 in thick, on the nose and on both wing panels) raised CDmin by 75-95 % through friction and strip drag, and Bowshock has no protuberance for a trip strip. The fixed-transition `CNa` and `Xcp_cal` rows are scored (the strips do not change them within the uncertainty; the report's Fig. 4 shows differences of at most 0.003 per degree in CL_alpha).
* **Uncertainty:** digitising, plus the report's stated precision (CL +-0.0004, CD +-0.001, CDb +-0.002, Cm +-0.002, not stated as 1 sigma) converted to body area: 0.4-0.6 in `CNa`, 0.015-0.03 cal in `Xcp_cal`, 0.0097-0.013 in the drag rows. The registry floors (3 % of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of drag) apply; the stated values are kept in the notes as `u_stated`.
* Not scored (left in `raw.csv`): CN(alpha), CD(alpha), Cm(alpha) of the clean model at M 1.62 and 1.94 (Cm: x 20.37, moment point 5.94 d) and the Fig. 9 cross-check.
* Geometry gaps: the nose contour is mapped to a tangent ogive (<= 0.03 d radial error); the wing thickness is the one at the exposed root with a constant-thickness panel (the real one thins to the tip, constant 0.04 t/c); the part of the wing inside the body, the sting windshield and flare, and the trip strips are not modelled; the wing is a flat-pair section `biconvex` with sharp edges (LE/TE thickness zero is an inference of the digitiser).
* Suspicious/inconsistent: the report prints Re = 0.60e6 on c_bar, inconsistent with c_bar = 1.847 in (gives 0.82e6); irrelevant here (the body-length value is used). The report has no data tables: all points are digitised from figures.


## Split assignment

Report NTRS 19930084038; category B, 2nd: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA TN 3300 (AGARD Calibration Model B, Langley 9-inch supersonic tunnel)

## Citation
Bromm, August F., Jr.: *Investigation of Lift, Drag, and Pitching Moment of a 60 deg Delta-Wing-Body Combination (AGARD Calibration Model B) in the Langley 9-Inch Supersonic Tunnel.* NACA Technical Note 3300, National Advisory Committee for Aeronautics, Langley Aeronautical Laboratory, Langley Field, Va., September 1954 (tests July 1954).
URL: https://ntrs.nasa.gov/citations/19930084038  (local PDF /tmp/aero-data/_pdf/19930084038.pdf, 19 PDF pages; printed page n = PDF page n+1).

## Measurement
- MEASURED, wind tunnel (not flight, not computed). Langley 9-inch supersonic tunnel: continuous-operation closed-circuit, ~9 in square test section, interchangeable nozzle blocks, 11 turbulence-damping screens ("turbulence level considered low").
- Mach numbers: ONLY 1.62, 1.94, 2.41 (M accuracy +-0.01). (The brief mentioned 1.62-4.65; this report contains no data above 2.41.)
- Reynolds number: ~3.0e6 based on body length (6.8 in = 0.567 ft, i.e. ~5.3e6 per ft); the report also prints 0.60e6 based on c_bar. NB: 0.60e6 is inconsistent with c_bar = 2/3 x 2.771 in = 1.847 in (which gives ~0.82e6); 0.60e6 corresponds to c_bar = 1.36 in (= 2/3 x the 2.078 in exposed root chord). Moment-reference consistency (below) supports c_bar = 1.847 in, so I treat the 0.60e6 as a report inconsistency. In data.csv the reynolds column is Re on body length (3.0e6); tunnel pressure/temperature not stated.
- Six-component external self-balancing mechanical balance; angle of attack by optical mirror system in the model base. Sting supported (sting windshield, see geometry.md). Alpha range tested -6..+6 deg (plots show -2..6 at M=1.62 and 2.41, -6..6 at M=1.94).
- Conditions: clean model (natural transition) and fixed transition (3/16 in trip strips, see geometry.md).
- Stated precision (least-squares combination of balance errors): CL +-0.0004, CD +-0.001, CDb (base drag) +-0.002, Cm +-0.002, alpha +-0.01 deg, M +-0.01 (p. 5 printed = PDF p. 6; whether these are 1-sigma is not stated).
- Corrections: drag and pitching moment are REDUCED TO ZERO BASE DRAG (base pressure = free-stream static) using the 4 annulus probes and the balance-box pressure; CD and Cm in Figs. 3 and 4 and "CD,min" are therefore forebody values with the sting present, NOT base-drag-inclusive. Base drag CDb was measured in a separate test (alpha = 0, thin hollow sting 0.375 d, 3.6 d long, "sting effects negligible") and added back only in Fig. 9. No wall-interference/blockage correction is mentioned. Sting windshield/base diameter ratio (0.5) is stated to border on critical for support interference (potential interference not quantified).
- Reference quantities (report): total wing area, c_bar = 2/3 root chord, moment reference 2/3 root chord from wing apex (see geometry.md). Cm positive nose-up.

## Figures used and digitising (all by me from the PDF; the report has NO data tables)
Rendering with pypdfium2 at 6x (3372 px wide page = 562 pt); gridlines located by row/column darkness profiles to calibrate axes (axis ticks cross-checked against printed labels), symbol centres read from 5-12x crops (using the dot at the symbol centre where present, else circle/square/diamond geometry), then re-plotted over the page for a second-pass check (Fig. 3 overlays checked visually; Fig. 4/5/9 compared with each other, see below).

| Report fig | PDF page | Content | Points digitised | Digitising error |
|---|---|---|---|---|
| Fig. 4 (CL_alpha, Cm_alpha, CD,min, CDb vs M) | 15 | clean + fixed transition at 3 Mach | 24 symbols | ~+-3 px of 740 px axis span = +-0.4 % of span (CLa +-0.0004/deg); squares partly hidden behind circles -> +-0.0012/deg; CDmin +-0.0005 |
| Fig. 5 (x_cp vs M, body diameters from nose; moment ref marked) | 16 | clean + fixed transition | 6 symbols | +-0.015 D (circles), +-0.03 D (squares partly hidden, centre inferred from visible edges and symbol size) |
| Fig. 3(a,b,c) (CL, CD, Cm vs alpha, CDb = 0) | 12, 13, 14 | clean model only | CL 31, CD 31, Cm 20 points | +-3 px of 79.4 px per 0.02 CL -> +-0.0008 CL; CD +-0.0005; Cm +-0.002 |
| Fig. 9 (CD at zero lift incl./excl. base drag vs M) | 19 | cross-check only | 12 symbols | +-0.0005 |

Notes on identification of clean vs fixed-transition symbols: flagged symbols (short tick lines) and dashed curves denote fixed transition; I took the symbol on the solid curve with no flag as "clean". Where clean and flagged symbols coincide, the shared position is used. Fixed-transition Fig. 3 curves were NOT digitised. Clean/flagged CL ordering was checked against the Fig. 4 slopes (clean CLa higher at M=1.62, transition slightly higher at 1.94 and 2.41).

## How quantities in data.csv were obtained
- CNa (per rad, body-area reference): report plots CL_alpha (per DEGREE, S_wing basis) in Fig. 4. CNa = (CL_alpha x 57.2958 + CD0) x S_wing/Sref with S_wing/Sref = 8.820, the +CD0 term because CN = CL cos a + CD sin a. The report does not state the alpha range over which the slope was fitted.
- Xcp_cal_from_nose: read directly from Fig. 5 (plotted in body diameters from the nose; no conversion). Consistency check: x_cp = x_ref - (Cm_alpha/CL_alpha) c_bar/d with x_ref = 5.943 D, c_bar/d = 2.309 and my Fig. 4 slopes gives 5.67, 5.58, 5.39 D (M = 1.62, 1.94, 2.41) vs 5.70, 5.61, 5.40 read from Fig. 5.
- CD0 (excl. base): "CD,min" of Fig. 4 = zero lift and zero base drag, x 8.820 (Sref(body)). CD0 (incl. base): CDmin + CDb from Fig. 4 (base pressure acting on the sting-supported base annulus; wind-tunnel base drag with sting, NOT a free-flight value); Fig. 9 "base drag added" symbols agree within 0.001 (S_wing basis).
- CN vs alpha: CN = CL cos a + CD sin a using the digitised CL and CD at the same alpha, x 8.820. CD (wind-axis drag, zero base drag) x 8.820. Cm x 20.37. Only M=1.62 and 1.94 Cm digitised (clean Cm symbols pair with flagged symbols close together; at M=1.62 alpha = -2, 1 and M=2.41 all alpha were skipped because the clean symbol could not be separated reliably).
- Cm_alpha from Fig. 4 (per deg, S_wing,c_bar basis; not in data.csv because quantity not in the allowed list): clean 0.0052 (M=1.62), 0.0059 (1.94), 0.0078 (2.41); fixed transition 0.0058, 0.0059, 0.0071; +-0.00015.
- CDb from Fig. 4 (S_wing basis): clean 0.0197, 0.0169, 0.0148; fixed transition 0.0178, 0.0169, 0.0148; +-0.0008 (report +-0.002).

## Caveats
- CL(alpha=0) is not exactly zero in the plots (about -0.001 at M=1.62, +0.001 at 1.94, +0.003 at 2.41; model/flow alignment); values are given as plotted.
- CL slope is curved (concave) at M=2.41 for negative alpha (CL(-2) = -0.0555 vs +0.069 at +2 on S_wing basis).
- Clean-model results are at Re ~3e6 on body length, boundary layer probably transitional; the fixed-transition results are close to fully turbulent (CDmin 75-95 % higher, due to skin friction plus strip drag).
- All CNa/CD0/CN/CD/Cm rows are on body-area basis (converted); raw S_wing-basis numbers are in each row's notes. Convert back by dividing by 8.820 (Cm: 20.37).
- Total uncertainty in data.csv combines digitising and (where applicable) the report's stated precision, as an approximate 1-sigma estimate; the report does not say whether its precision figures are 1-sigma.
- Free-flight data for the same model (NACA TN 3081, ref. 7 of this report) are shown only as an extrapolated curve in Fig. 9 and are not included in data.csv.
