# NACA RM L52D15a (Ulmann & Dunning 1952): ogive-cylinder bodies of fineness 9 and 12, alone and with two planar fins, Mach 4.06

**Split:** holdout

## Registry notes

* Wind-tunnel data (Langley 9x9-in Mach 4 blowdown tunnel, sting-mounted internal balance), single Mach number 4.06, from plots (no tables in the report). NTRS 19930087140 (report RM L52D15a). Fins: the body-alone variants `f9_body`, `f12_body` have none; the six others carry a PAIR of planar fins (half-delta `delta`, rectangular `rect`, Bell X-2 trapezoid `x2`), in the plane perpendicular to the pitch plane (a lifting pair, `angles_deg = [90, 270]`). Rows carry `vehicle=`.
* Quantities: `CNa` and `Xcp_cal` only (the report has no drag or damping). Reference area pi d^2/4 = 0.7854 in^2, d = 1 in (the report's S). No CD0 / CA_nobase is staged because none is measured.
* `CNa`: (a) at `alpha_deg = 0`, the digitiser's derived initial slope per radian (quadratic CN = a alpha + b alpha^2 through the origin fitted to the Fig 2 points up to 5 degrees; the quadratic coefficient is large, the body-alone slope has curvature of 14 to 15 /rad^2); (b) secants CN/alpha per radian at every digitised Fig 2 point with 3 <= alpha <= 5.1 degrees (CN(0) = 0 as the registry assumes), each at its own measured `alpha_deg`; these use the same Fig 2 points as the fit, so they are not independent of (a). The report's own printed values are CN vs alpha plots only.
* `Xcp_cal`: the report gives c.p. in calibres forward of the BASE (the moment centre is the base); converted to calibres from the nose tip as L/d - c.p. (L/d = 9 or 12). Scored: the short ticks on the alpha = 0 axis of Fig 7 (the report's c.p. at alpha = 0 from the slope of large-scale Cm-CN plots) and every Fig 7 point with 3 <= alpha <= 5.1. Tagged `use=reference`: points at alpha < 3 (c.p. = Cm/CN with CN < 0.2: the report's Cm accuracy of +-0.07 makes them scatter 0.3 to 1 cal, visible in the plot as the clusters at alpha 1 to 2) and at alpha > 5.1 (large incidence, where body-alone c.p. moves 1.5 cal aft with alpha; the clean small-incidence quantity is scored instead).
* **Mach-gradient correction not applied:** the report says the tunnel Mach gradient (-0.01 per in) puts the experimental c.p. 0.07 cal too far aft; the plotted/digitised data are uncorrected; this is smaller than the 0.1 cal floor.
* `reynolds`: the report's Re 16.8e6 (F9, 9 in) and 22.3e6 (F12, 12 in) on BODY LENGTH divided by the length in metres (7.35e7 and 7.32e7 per m; the raw file stores the per-length value).
* **Uncertainty:** the digitiser's per-row values (CN +-0.02 combining the report's +-0.01 and digitising; c.p. +-0.12 / tick +-0.10 cal; derived slopes +-0.3 (body) and +-1.0 /rad (finned)); `mkrow` applies the floors (3 % of CNa, 0.1 cal of Xcp) where they are bigger (the stated value is in the notes as `u_stated=`). Secant uncertainty is the CN uncertainty divided by alpha in radians.
* Geometry gaps: the 3/8-in sting (5.25 in aft of the base, and the report applies no sting or base-pressure correction), the blunt fin trailing edge (0.1 in) and the fin-body fillet; the nose tip is taken sharp; "hexagonal" fin section with the 9/16 in LE wedge fraction of the root chord stands in for the wedge + blunt-TE plate (affects only drag). The finned models are tested at M 4.06 with fins in the horizontal plane; Bowshock's fin-body interference for a 2-fin pair is by `angles_deg`.
* Checked against the PDF: page 19 (Fig 7a) c.p. of the body at alpha = 1 (6.16 cal from base -> 2.84 from nose), the finned c.p. levels (delta about 3, rectangular about 2.6, X-2 about 2.2 from base) and the alpha = 0 tick against the plot; the text confirms the c.p. ordering of fin planforms and the base moment centre.


## Split assignment

Report NTRS 19930087140; category B, 3rd: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA RM L52D15a

## Citation
Ulmann, Edward F., and Dunning, Robert W.: *Some Effects of Fin Plan Form on the Static Stability of Fin-Body Combinations at Mach Number 4.06.* NACA Research Memorandum RM L52D15a, Langley Aeronautical Laboratory, National Advisory Committee for Aeronautics, Washington, 2 July 1952 (declassified 8 April 1957). 21 PDF pages.
- NTRS record: https://ntrs.nasa.gov/citations/19930087140
- PDF: https://ntrs.nasa.gov/api/citations/19930087140/downloads/19930087140.pdf (local copy /tmp/aero-data/_pdf/naca_l52d15a.pdf)

## Scope check
The task said "fineness-ratio 9 and 12 ogive-cylinder models; check whether fins/tails are included". Answer: both. Each fineness ratio was tested as (a) BODY ALONE and (b) with TWO planar tail fins in three planforms (rectangular, half-delta 75 deg, Bell X-2 trapezoid) with equal exposed area (2.37 in^2 per fin). All 8 configurations are in data.csv; body-alone rows are labelled "body alone (no fins)". Single Mach number M = 4.06; there are no CA / CD / CD0 / damping data (only normal force, pitching moment, centre of pressure). Fins are two planar fins, not four, and are blunt flat plates with a wedge LE.

## Data used
| Figure | PDF page | Content | Used for |
|---|---|---|---|
| Fig. 1 | 11 | model drawings | geometry |
| Fig. 2(a) | 12 | CN vs alpha, fineness ratio 9, 4 configurations (body, delta, rectangular, X-2) | CN rows |
| Fig. 2(b) | 13 | same, fineness ratio 12 | CN rows |
| Fig. 7(a) | 19 | c.p. (calibers from BASE) vs alpha, fineness ratio 9 | Xcp rows |
| Fig. 7(b) | 20 | same, fineness ratio 12 | Xcp rows |
Not digitised: Fig. 4 and 5 (same CN data replotted / fin increment DeltaCN), Fig. 6 (Cm vs CN: Cm = CN x c.p.(base) can be rebuilt from the rows given), Fig. 8 (c.p. of fin increments), Fig. 3 (schlieren). The report has no data tables; everything is from plots (open symbols = experiment; curves = theory).

## Digitising method
Pages rendered at 4x (pypdfium2) and deskewed by maximising grid-line sharpness (page 12 -0.1 deg, page 13 -0.5 deg, pages 19/20 ~0). The panel grid lines (CN every 0.2, alpha every 1 deg; c.p. lines every 0.5 caliber) were detected automatically and used for calibration; each panel's own frame positions were used (panel-to-panel scale differences of 1-2 %). Symbols found by normalised cross-correlation with synthetic circle/square/diamond/triangle templates, then checked on zoomed overlays; overlapping and line-occluded symbols (the alpha = 1-2 deg clusters of the finned models, where several runs lie within 0.2 deg) were read by eye from zooms. The symbol drawn next to the "Experiment" label at alpha ~ -0.3 deg in every panel is a legend marker, not data, and was excluded. A short horizontal tick on the alpha = 0 axis of each Fig. 7 panel is the report's experimental c.p. at alpha = 0 (from the slope of large-scale Cm-vs-CN plots) and is included as an alpha = 0 Xcp row.
Counts: CN: 9, 16, 12, 11, 11, 13, 12, 9 points (F9 body, F12 body, F9 delta, F9 rect, F9 X-2, F12 delta, F12 rect, F12 X-2) = 93; Xcp vs alpha: 9+20+12+11+12+13+13+12 = 102; Xcp(alpha=0) ticks: 8; derived CNa: 8; total 211 rows. Overlay of the converted CN points on both pages was inspected and agrees with the symbols.
Estimated digitising error (1 sigma): CN +-0.015 (alpha <= 5 deg; up to +-0.03 for clustered/overlapping symbols), alpha +-0.1 deg (alpha is the measured actual angle, hence not integer), c.p. +-0.05 caliber for isolated symbols, +-0.1 caliber for overlapping symbols; alpha = 0 tick +-0.05 caliber. The data.csv `uncertainty` column combines these with the report's own accuracies (CN +-0.01, c.p. +-0.1 caliber).

## Measurement set-up and the report's stated accuracy
- Langley 9- by 9-inch Mach number 4 blowdown tunnel (described in ref. 2 of the report: Ulmann and Lord, NACA RM L51D30). Constant settling-chamber pressure; strain-gage balances inside the models on stings measured normal force and pitching moment; angle of attack taken from schlieren negatives with an optical comparator (actual running alpha). Humidity kept low enough to avoid condensation.
- M = 4.06; Re (body length) = 16.8e6 (F9) and 22.3e6 (F12).
- Stated probable uncertainties: CN +-0.01; Cm +-0.07; c.p. +-0.1 caliber; alpha +-0.10 deg. The average stream Mach-number gradient (-0.01 per inch downstream) is said to put the experimental c.p. 0.07 caliber too far aft; this correction was NOT applied to the plotted (and digitised) data.
- No corrections for sting interference, base pressure or wall effects are described (tunnel-wall and sting effects unknown).

## Caveats
- c.p. in the report is in calibers measured forward from the BASE of the body; data.csv gives Xcp_cal_from_nose = L/d - c.p. (L/d = 9 or 12). Moment centre = body base.
- Xcp at alpha <~ 2 deg scatters strongly in the report (c.p. = Cm/CN with CN small); trust the alpha = 0 slope-derived tick values and the alpha >= 3 deg rows more than the 1-2 deg rows.
- CN is based on body frontal area (not fin area); the finned values include fin-body interference, and the two-fin pair is in the horizontal plane while pitching in the vertical plane.
- The derived CNa rows (`CNa`) are MY derived initial slopes (quadratic fit through the origin to alpha <= 5 deg; per radian), not numbers printed in the report; finned values are uncertain to about +-1/rad because of the clustered low-alpha points.
- Fineness ratio 12 finned runs end at alpha = 7 deg.
- Rows labelled "Fig 7" c.p. are plotted experimental values, not model predictions (predictions of refs 3-7 are plotted separately and are not in data.csv).
- Body: tangent ogive nose 3.03 cal + cylinder; Mach 4.06 is far outside the range of typical subsonic/low-supersonic model rocketry, so use mainly as a high-Mach body normal-force/c.p. check (body-alone rows).
- Report OCR contains digit errors ("14.06" for 4.06, "L72D15a"); numbers above were checked on page images.
