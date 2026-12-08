# Allen 2001 (NASA/TM-2001-210652): body alone, Mach 0.6-3.95

**Split:** holdout

## Registry notes

* Wind-tunnel data (Langley 8-ft TPT and UPWT), sting-mounted. `CNa` (per rad) and `Xcp_cal` are the digitiser's derived slopes at alpha = 0 (least-squares line over about -2 to 4 degrees, intercept included), so the model is evaluated at `alpha_deg = 0`. `CA_nobase` is the tabulated axial force (base-cavity pressure force removed, i.e. without the base) interpolated to alpha = 0 by a quadratic fit over |alpha| <= 4.2 degrees; the model's `total - base` is compared with it.
* `reynolds` is per metre (the raw file has it per foot).
* **Uncertainty:** the report states none; the stated column of `raw.csv` is the fit standard error of the slope. The registry's floors (the ones of the Arcas and Basic Finner data: 3 % of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of `CA_nobase`) are used when the fit error is smaller; the fit error is kept in the notes as `u_stated`.
* Geometry gaps: the nose tip is taken as sharp (no tip radius is stated); the sting and base-cavity venting are not modelled.


## Split assignment

Report NTRS 20010020654; category A (the report has finned configurations), 7th: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: Allen (2001), NASA/TM-2001-210652 -- body-alone data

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
- Table 4(kk) "Body alone": printed pages 156-159 = PDF pages 164, 165, 166, 167 (Table 4 header/caption on PDF p. 164). One table per Mach number: M 0.60 (Test 1056 Run 2, 16 points, alpha -1.37 to 23.12), M 0.90 (Test 1056 Run 1, 16), M 1.20 (Test 1056 Run 36, 15), M 1.60 (Test 1802 Run 109, 20, alpha -2.03 to 29.93), M 2.00 (Test 1802 Run 110, 20), M 2.30 (Test 1629 Run 150, 20), M 2.96 (Test 1629 Run 153, 20), M 3.95 (Test 1629 Run 154, 20).
- Geometry: Fig. 2 (printed p. 257, PDF p. 265); symbols and definitions PDF p. 7-8 (printed v-vi) and p. 12 (coefficient definitions, text); Fig. 12 (PDF p. 276) for sign conventions; Test Conditions PDF p. 13.
- Rows transcribed into data.csv: all tabulated points with alpha <= 10.1 deg (i.e. -2.2 .. 10.1 deg) for CN, CA, Cm at all 8 Mach numbers (244 rows including derived), plus 8 CNa and 8 Xcp values derived by me.
- Not transcribed: alpha > 10.1 deg rows (up to 30 deg), and the fin columns CNF, CHM, CRBM (all 0.0000 for fin-off).

## Caveats
- Table 4(kk) at M 2.00 prints the alpha 27.76 row before 25.80 (both rows in the report in that order; irrelevant to this data set because only alpha <= 10.1 rows are used).
- Table 4(kk) at M 1.20 contains only 15 rows with a first alpha of -1.01 (no -2 deg point in the report).
- The body was sting-mounted with an internal balance; sting/support interference on base pressure is not quantified; CA is corrected for base cavity pressure.
- Body-alone slopes: CN(alpha) is nearly linear below 4 deg but the first points are close to the zero-offset; at M 1.20 the fit uses only 6 points (alpha -1.0..4.0) and has a large Xcp uncertainty (the lever arm is long, dCm/dCN poorly determined).
- Non-zero CN, Cm at alpha ~ 0 are real features of the tabulated data (see above); do not force through the origin.
