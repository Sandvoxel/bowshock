# NACA TN 3320 (Jackson, Rumsey & Chauvin 1954): RM-10 parabolic research body with four swept fins, free-flight zero-lift drag, Mach 0.85 to 3.3

**Split:** holdout

## Registry notes

* Free-flight data (Langley Pilotless Aircraft Research Station, Wallops Island; rocket-boosted, coasting (power-off) after burnout; CW-Doppler radar velocity-time differentiated and onboard longitudinal accelerometer (telemeter)), NACA TN 3320 (NTRS 19930084086; supersedes RM L50G24). Fins: yes (4 cruciform, 60 degree LE sweep). Quantity `CD0` only (95 scored rows, 0 reference): the report's CDT = total drag (D/(q S)) INCLUDING the base, S = maximum frontal area; so `CD0`, not `CA_nobase` (the base drag CDB is plotted separately but is not a registry quantity). The flights are ballistic with no angle-of-attack record: alpha = 0 is assumed (the drag is "zero-lift" only to the extent that the angle was small).
* Mach range of the scored rows: 0.866 to 3.30 (full scale) and 0.954 to 3.0 (half scale).
* Rows: 83 full-scale rows (`scale=full`): every individual flight symbol of Fig. 7 (models 1 to 3 unboosted, M up to 2.7 and Re up to 2.1e8 on length; model 4 boosted, M 2.1 to 3.3, Re 4.5e7 to 1.7e8 on length), plus the authors' faired mean curve of Fig. 10 (solid) at M 1.435, 1.501, 1.568 only, where four models overlap and symbols are not separately digitised (the digitiser's own statement); the mean curve elsewhere repeats the symbols and is left in `raw.csv`. 12 half-scale rows (`scale=half`): the faired mean curve of the half-scale models A to E (Fig. 10 dashed), thinned to roughly every 0.1 in Mach (the digitiser's samples every 0.067 M are not independent); Fig. 8 symbols were not digitised. The digitiser's 7 `PRINTED value (text)` rows (rounded numbers quoted for the same mean curves) stay in `raw.csv` only. Each symbol is its own row (models and instruments are not averaged).
* One geometry for both scales: the half-scale model is similar in shape, so `geometry.toml` is the full scale body in inches; Reynolds number is the only thing that differs (and the half-scale base differs, see gaps).
* `reynolds`: the digitiser's value read from the report's Fig. 4 (Re on BODY LENGTH vs Mach, +-5e6 full scale and +-10e6 half scale) divided by the body length in metres (12.2 ft = 3.719 m full scale, 6.1 ft = 1.859 m half scale). Re per metre is 0.9e7 to 5.5e7 at full scale (the free-flight Reynolds numbers are very high and, for the unboosted models, close to sea level).
* **Uncertainty:** the report's own accuracy as the digitiser transcribed it: +-0.005 in CD at supersonic Mach (about +-0.008 between models of the same scale, +-0.015 half scale), +-0.010 at M < 1.2 where the rise is steep (+-0.01 in Mach is worth +-0.02 in CD at M 0.95 to 1.0); the registry floor (0.005) is not binding. The digitising error (0.002 to 0.003) is below these. These are the report's probable accuracies, not formal 1-sigma.
* Geometry gaps: the body is one parabola (nose to base): the registry nose is the equivalent tangent ogive (agreement to 0.01 in on 12 in) and the aft part is four conical frusta along the parabola (no curved transition exists; the true body is a smooth arc); the base is flat with the burnt-out sustainer nozzle in a cavity (exit 6.25 in, 16 bleed holes) which Bowshock treats as a plain base (full-scale CDB about 0.04, half-scale 0.025, so the base term in the data is configuration dependent: half-scale internal base geometry differs from full scale); the fins are cast onto a magnesium tail cone with no fillet in the drawing; fin tips are aft of the body base (not representable as a constraint, geometry accepts it); fin streamwise chord 17.5 in is read from the printed stations (the printed 9.07 in normal chord would give 18.1 in); the base annulus rim and the fin thickness are drawn values.
* Judgement call: full-scale unboosted and boosted flights are on the same geometry and not distinguished by vehicle; the boosted model 4 has much lower Re at the same Mach, but the report finds the difference between models inside +-0.008 and does not separate it. The very high Reynolds numbers (1e8 per body length) and the unspecified laminar fraction are the main uncertainty for a turbulent-skin-friction build-up.
* Checked against the PDF: Fig. 1 (profile equations, Sta 90, 129, 146.5, base radius 3.636, 35.88 tip-to-tip, t/c 0.10) and Fig. 7 (CDT about 0.25 to 0.26 at M 1.05 to 1.3, 0.22 at M 1.8, 0.175 at M 3.3, steep rise at M 0.9 to 1.0 from 0.15) against the digitiser's rows: consistent. The text of the PDF is not extracted in `/tmp/aero-data/_pdf` (no `.txt`), so the printed text statements are taken from the digitiser's notes.


## Split assignment

Report NTRS 19930084086; category A, 3rd: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA TN 3320 (RM-10 free-flight drag)

## Citation
Jackson, H. Herbert; Rumsey, Charles B.; Chauvin, Leo T.: *Flight Measurements of Drag and Base Pressure of a Fin-Stabilized Parabolic Body of Revolution (NACA RM-10) at Different Reynolds Numbers and at Mach Numbers From 0.9 to 3.3.* NACA Technical Note 3320. National Advisory Committee for Aeronautics, Langley Aeronautical Laboratory, Langley Field, Va., November 1954 (tests dated August 1950; supersedes the then-classified NACA RM L50G24, 1950).
NTRS record: https://ntrs.nasa.gov/citations/19930084086
PDF used: `https://ntrs.nasa.gov/api/citations/19930084086/downloads/19930084086.pdf` (22 pages; printed page number = PDF page - 2).

## Suitability
Suitable. Cruciform 4 fins (60 deg LE sweep) on a pointed parabolic body, ballistic free flight, zero-lift total drag with base, Mach 0.85-3.3 (full scale) and 0.9-3.0 (half scale), Re on length 14e6-210e6 (full), 15e6-110e6 (half). Aero-model caveats: very high Reynolds number; unusual blunt base with an open rocket-nozzle cavity (see geometry.md); no angle-of-attack data.

## What is in the report and what was digitised
| Figure | PDF page | content | used |
|---|---|---|---|
| Fig. 1 | 13 | configuration, profile equations, fin dimensions | geometry.md |
| Fig. 4 | 16 | Reynolds number vs Mach for each model/booster | Re column (read from curves, +-5e6 full scale, +-10e6 half scale) |
| Figs. 5,6 | 17,18 | base/nozzle internal layout | geometry.md |
| **Fig. 7** | 19 | **full-scale total CDT and base CDB vs Mach, symbols for models 1-4** | **CDT digitised symbol by symbol (80 points)** |
| Fig. 8 | 20 | half-scale CDT, CDB, models A-E | NOT digitised symbol by symbol (5 models x 2 instruments overlap into a band 0.02-0.03 wide, symbols unresolvable); half-scale rows come from Fig. 10 instead |
| Fig. 9 | 21 | base-pressure coefficient | not used |
| **Fig. 10** | 22 | mean (faired) CDT, CDB of full-scale and half-scale models | **digitised: full-scale solid curve M 1.4-3.3 (26 pts), half-scale dashed curve M 0.95-2.9 (23 pts)** |
| Fig. 11 | 22 | forebody CDT - CDB | not used |
| text | 5-8 (printed), PDF 7-10 | accuracy, quoted mean values | 7 printed rows (3 at full scale, 3 at half scale, 1 shared point at M 2.9 written for both scales) |

Base-drag CDB (about 0.04 full scale average, 0.025 half scale; max ~0.05 at M ~1.0) is stated in the report but is not a quantity allowed in data.csv, so it is not tabulated.

## data.csv series (column `notes` identifies each row)
* `FS model N Doppler/Telemeter symbol (...)` - individual flight data points read from Fig. 7. Models 1,2,3 are unboosted (M <= 2.7); model 4 is boosted (higher altitude/lower Re; D-shaped symbols, M 2.1-3.3). Doppler = CW Doppler radar velocity-time record differentiated; Telemeter = onboard longitudinal accelerometer. Symbol types: model 1 circle (Doppler)/square (telemeter); model 2 diamond; model 3 triangle (Doppler) / right-triangle (telemeter); model 4 D-shape (telemeter).
* `FS mean curve (solid, Fig 10)` - the authors' arbitrarily averaged full-scale curve. Used for M 1.4-2.6 where 4 overlapping model symbols cannot be separated, and at M 2.7-3.3 as a cross-check of model 4.
* `HALF-scale mean curve (dashed, Fig 10)` - half-scale (6.1 ft) mean curve, Sref = 0.196 ft2. Includes models A-E. The report states the full-scale curve is higher by about 0.015 over M 1.0-2.5 (digitised difference 0.012-0.015), and the curves meet at CDT = 0.195 at M 2.9 (printed).
* `PRINTED value (text)` - numbers quoted in the text (tabulated, not digitised).

Model-variant summary (full scale): models 1,2,3 identical in shape, unboosted, Re up to 210e6, differ by up to +-0.008 in CDT (report); model 4 identical shape but boosted (Re 14e6 at M 1.5 up to 170e6 at M 3.3, lower than models 1-3 at the same Mach). Half-scale: A (3.25-in Mark 7 sustainer, M<=1.6), B (booster: 5-in HVAR, M<=2.1), C,D,E (6.25-in ABL Deacon booster, M<=3.1). Surface condition: all models smooth and highly polished at launch; no rough/ trip variants were tested.

## Digitising method
* Fig. 7 / Fig. 10 / Fig. 8 PDF pages rendered with pypdfium2 at 5x (3730 x 2820 px). Calibration: all 14 vertical grid lines (M = 0.8 ... 3.4, every 0.2, linear fit) and the horizontal grid lines (CDT 0, 0.1, 0.2, 0.3) were located by line detection; the scan is slightly rotated (grid skews by +0.0078 px/px vertically and -0.0023 px/px horizontally) and this was corrected locally.
* Fig. 7 symbols: centre dots read by eye on 4-5x crops with a 20-25 px overlay grid (automatic blob / template detection failed on the overlapping hand-drawn symbols); read coordinates were overlaid on the page to verify (checked; markers sit on the symbol centres).
* Fig. 10: curve centre-lines found by column scans (run detection) at 50-px steps and converted with the local 0.2 grid line as datum.
* Fig. 4 Reynolds curves read by eye at 0.2 Mach steps (curves are drawn lines; +-5e6 full-scale, +-10e6 half-scale; the half-scale value is a mean over the A/B/C-E curves available at that Mach).
* Points: 136 rows total in data.csv (80 Fig. 7 symbols, 26 Fig. 10 full-scale mean, 23 Fig. 10 half-scale mean, 7 printed).
* Estimated digitising error: CD +-0.002 (symbol centre, 1 px = 0.00045), +-0.003 on the Fig. 10 curve readings (line width, hand-drawn); Mach +-0.004 (symbols), +-0.01 on steep sections (M 0.9-1.05). Printed values: exact to the digits printed.

## The report's own stated accuracy (text pp.5-6)
* Total drag coefficient: maximum discrepancy between models of the same scale +-0.008 (about 3.5 %) full scale, +-0.015 (about 6.5 %) half scale at any supersonic Mach number; accuracy of the mean curves "probably around +-0.005 over the supersonic speeds for both scales"; transonic and subsonic "somewhat less, probably about +-0.01".
* `uncertainty` column = these quoted values (0.005 for M >= 1.2, 0.010 for M < 1.2; digitising error is smaller and not added). They are the report's "probable"/maximum accuracy, not formal 1-sigma.
* Base-pressure coefficient +-0.03 (transonic), base-drag coefficient +-0.01 transonic, +-0.003 at M 2.5 (not tabulated here).
* Mach-number accuracy and Reynolds-number accuracy not stated.

## Caveats
* "Base drag included": CDT includes the base drag of the blunt base (base area / S = 0.367) with the open rocket-motor nozzle (power-off, after burnout); the report suggests afterburning/different internal base geometry changed half-scale base drag by 25-50 %, so the base term is somewhat configuration dependent. Forebody + fins drag = CDT - CDB (Fig. 11, about 0.19-0.21).
* Free flight, decelerating trajectory after burnout; zero-lift (alpha ~ 0) assumed; no angle of attack recorded.
* Boundary layer: very high Re (up to 2e8). Laminar/transition state not stated; the report argues a larger fraction of laminar flow on the half-scale models and notes boundary-layer skin-friction measurements in a companion report (Rumsey and Loposer, NACA RM L51B12). Skin friction decreases with Mach number, part of the CDT decrease. Aerodynamic heating effects on surface finish judged small.
* Mach number: from CW Doppler velocity and radiosonde temperatures; no M uncertainty is stated. Digitising adds about +-0.004 in M. Between M 0.95 and 1.0 the CDT rise is steep (dCD/dM of about 1.5-2), so a +-0.01 Mach error is worth +-0.02 in CD there.
* Telemetered points (models 1, 3) cover M 0.85-1.4; CW-Doppler points (models 1-3) begin near M 1.4 and cover higher Mach; the two instruments agree within symbol size where they overlap (M about 1.4).
* One range where individual symbols are not separately digitised: M 1.36-1.62 (cluster of 4 overlapping models, mutually within about 0.01); the Fig. 10 mean curve is used there.
* Reynolds numbers in data.csv are read from Fig. 4 and are "on body length (12.2 ft full scale; 6.1 ft half scale)".
* No sting, tail nut or support: the models flew free (booster/sustainer rockets are internal to the model). The standard NACA launch fittings are not described.
* Mach-1.0 region: do not interpolate through the rise between M 0.95 and 1.05 without care (+-0.01 in M is about +-0.02 in CD).
