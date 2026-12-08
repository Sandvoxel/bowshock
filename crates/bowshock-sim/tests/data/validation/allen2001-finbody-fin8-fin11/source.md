# Allen 2001 (NASA/TM-2001-210652): body with Fin 8 (delta) and Fin 11 (trapezoid) pairs, Mach 0.6-3.95

**Split:** holdout

## Registry notes

* Wind-tunnel data (Langley 8-ft TPT and UPWT), sting-mounted, two opposed fins in the plane perpendicular to the pitch plane, deflection 0. The two fins are the variants `fin8` and `fin11` of `geometry.toml` (rows carry `vehicle=fin8|fin11`). `CNa` and `Xcp_cal`: the digitiser's slopes at alpha = 0 (see `allen2001-body-alone`); `CA_nobase`: forebody axial force interpolated to alpha = 0 (quadratic fit, |alpha| <= 4.2 degrees). `reynolds` converted from per foot to per metre.
* **Uncertainty:** the report states none; the fit standard errors of `raw.csv` are raised to the registry floors (3 % of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of `CA_nobase`); the fit error is kept in the notes as `u_stated`.
* Geometry: all dimensions are printed except the leading-edge sweeps (read from Fig. 11: 63.4 and 45 degrees) and the fin edge bluntness (not stated: sharp assumed). The fin section is a modified double wedge (wedges at both edges, flat between): `Hexagonal(f)` with `f` from the printed thickness ratio and the 6.2 degree included angle. Fin pair: `angles_deg = [90, 270]`, i.e. both fins at full lift to a pitch-plane crossflow (the model's 1-2 fin sets are weighted by `sin^2` of the roll angle).
* The sting and the 0.01 in gap between the root chord and the body are not modelled.


## Split assignment

Report NTRS 20010020654; category A, 7th: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: Allen (2001), NASA/TM-2001-210652 -- Fin 8 and Fin 11 on body, delta = 0

## Citation
Allen, Jerry M.: "Parametric Fin-Body and Fin-Plate Database for a Series of 12 Missile Fins." NASA/TM-2001-210652, NASA Langley Research Center, Hampton, VA, January 2001.
URL: https://ntrs.nasa.gov/citations/20010020654 (NTRS ID 20010020654). Test dates/entries: Langley 8-Ft TPT test 1056; UPWT tests 1802 (low-speed section) and 1629 (high-speed section).

## Facilities, conditions, accuracy
- Wind tunnels: NASA Langley 8-Foot Transonic Pressure Tunnel (M 0.60, 0.90, 1.20) and Langley Unitary Plan Wind Tunnel (UPWT; M 1.60, 2.00 in low-speed section; M 2.30, 2.96, 3.95 in high-speed section). All data are WIND TUNNEL (sting-mounted, six-component internal strain-gauge balance).
- Unit Reynolds number per ft: 2.7e6 (M 0.60), 2.0e6 (M 0.90), 1.7e6 (M 1.20), 2.0e6 (M 1.60-3.95) (printed in each table header). CSV column reynolds = Re per FOOT. Re on body length (36 in = 3 ft) = 3 x value. Boundary layer tripped with grit near the nose (No. 80, 60, 35 in 8-ft TPT / UPWT low / UPWT high).
- Corrections stated: model angle of attack corrected for balance and sting deflection under load and for test-section flow misalignment; axial force corrected for base-cavity pressure (the chamber pressure minus freestream static pressure times base area was subtracted, so CA excludes base-pressure force relative to freestream: i.e. CA is "forebody" axial force, NOT total drag; CD0 not given because CA (body axes) is not converted to drag by the report). No wall/blockage/sting-interference corrections are described.
- Stated measurement accuracy: the report gives NO balance accuracy, repeatability or uncertainty; hence the uncertainty column is blank for tabulated CN/CA/Cm. Only fit standard errors are given for derived CNa and Xcp.
- Sign conventions (Symbols list, p. 7 PDF / vi printed, and Fig. 12): forces and moments in the body axis system; CN positive up (normal force positive for positive alpha, nose-up angle of attack); CA positive downstream (drag-like positive); Cm = PM/(q Aref D), positive NOSE-UP. With the moment centre at 21.0 in (7 calibers), a stable configuration has CP aft of 7 D and thus dCm/dCN < 0. Check: nose-ogive body alone has dCm/dalpha > 0 (CP forward of the moment centre), as expected.
- Reference quantities: Aref = 0.0491 ft^2 (pi/4 D^2, D = 3.0 in), reference length D = 3.0 in, moment centre 21.0 in aft of nose (58.3 % of 36 in).
- Tabulated alpha includes a small zero-offset: CN at alpha ~ 0 is not exactly zero (e.g. CN ~ -0.044 at alpha = -0.02 deg for the body alone at M 0.60; the CN = 0 crossing lies at a nonzero alpha that varies with Mach number), and Cm is likewise nonzero. These offsets are in the tables as printed (probably flow-angularity/balance zero shifts); slopes are insensitive to it, rows are transcribed as printed.
- Derived quantities (CNa, Xcp_cal_from_nose): ordinary least-squares straight line fitted to the tabulated points with alpha between -2.3 and +4.1 deg (n = 6-7 points per Mach number), intercept free. CNa = slope of CN vs alpha converted to per radian. Xcp = 7.0 - dCm/dCN, calibers from nose, where dCm/dCN is the regression slope of Cm on CN over the same points (7.0 = moment centre in calibers; formula follows from nose-up-positive Cm = CN (x_mrp - x_cp)/D). The ratio of the separately fitted slopes agrees to within 0.15 cal (asserted in processing). Uncertainty = 1-sigma standard error of the regression slope only (small-sample, ignores balance error and slight nonlinearity of CN over the fit window, and is not a stated measurement accuracy). Fit sensitivity to the data window is probably larger than the quoted error for the body-alone tables; treat the body-alone CNa/Xcp values as +-0.1 per rad and +-0.2 cal [INFERENCE].

## How transcribed
Tables are typed-text (monospaced) in a scanned PDF with an OCR text layer whose decimal points were lost. I re-OCRed the page images with Tesseract (page rendered at 4x and at 5x scale, two independent passes, identical results except for stray-character artefacts such as "#", "£", "+" or a leading "4" in front of a number, which I removed), then compared against the page images for a sample of pages and for every table where the row count or the alpha ordering looked unusual (row counts of 15, 16, 20, 21 were checked). Also all CN, CA, Cm series were screened for smoothness (neighbour-interpolation residuals); no digit outliers were found. Estimated transcription error: probably zero on checked pages; I could not check every row by eye, so a few isolated digit misreads in unchecked rows cannot be excluded (estimated < 1 % of values, typically second-significant-digit issues like 3/8). 

## Tables and PDF pages used
- Fin 8 at delta = 0: Table 4(v), printed pp. 96-99 = PDF pages 104, 105, 106, 107. Runs: M 0.60 Test 1056 Run 39 (16 points); M 0.90 Run 38 (16); M 1.20 Run 37 (16); M 1.60 Test 1802 Run 114 (20); M 2.00 Run 115 (20); M 2.30 Test 1629 Run 95 (20); M 2.96 Run 98 (20); M 3.95 Run 99 (20).
- Fin 11 at delta = 0: Table 4(ee), PDF pages 140, 141, 142, 143 (printed pp. 132-135). Runs: M 0.60 Test 1056 Run 22 (15 points); M 0.90 Run 21 (15); M 1.20 Run 20 (15); M 1.60 Test 1802 Run 62 (20); M 2.00 Run 63 (20); M 2.30 Test 1629 Run 126 (20); M 2.96 Run 129 (20); M 3.95 Run 130 (21).
- Geometry: Table 1 and Table 2 (PDF p. 18, printed p. 10), Fig. 11 planforms (printed p. 267 = PDF p. 275), Fig. 2 (PDF p. 265), text PDF p. 10-13; sign conventions PDF p. 7-8, 12; Fig. 12 (PDF p. 276).
- Rows in data.csv: for each of the 3 fin configurations tables only the CONFIGURATION coefficients CN, CA, Cm with alpha <= 10.1 deg (first ~9-11 rows per Mach) plus derived CNa and Xcp_cal_from_nose per Mach number (8 + 8 per fin). Fin loads CNF, CHM, CRBM were not transcribed. Rows for the two fins are distinguished by the label "Fin 8 on body" / "Fin 11 on body" at the start of the notes column.

## Caveats
- Two-fin (horizontal pair) configuration; CN and Cm refer to the whole model including the body and both fins. The body alone data of folder allen2001_body_alone can be subtracted to give the fin contribution but the report does not give interference factors in these tables.
- Fin tables at M 0.60-1.20 may include a small fin-deflection / zero-load offset (fin balance corrected for temperature shifts by forcing zero fin load at alpha=0; the configuration balance data are not so adjusted: CN, Cm nonzero at alpha ~0).
- CN and Cm near M 1.2 for Fin 11 (CNa ~19.7/rad vs 16.9 at M 0.9) show a transonic jump; Fin 11 has only 6 points in the fit window at M 0.6-1.2 (alpha spacing -1.17, 0.02, 1.01, ...) and the first point (-1.17 deg) is the only negative-alpha data point, so the CNa fit there leans on the CN(0.00/0.02) point.
- Xcp is a configuration centre of pressure for the whole fin-body combination from the slopes near alpha = 0 (Xcp = 7.0 - dCm/dCN); it exceeds 7 calibers because the fins are aft of the moment centre.
- Fin thickness ratio and edge bluntness definitions are not stated in the report (geometry.md).
- The fin-off body data for the same Mach numbers are in the other folder (allen2001_body_alone) from the same tunnel entries.
