# NACA RM L54A27: Piland & Putland, free-flight zero-lift drag of a finned 1 in body with 30 deg and 40 deg cone noses, M 0.70-1.26

**Split:** holdout

## Registry notes

* **Source.** Piland and Putland, NACA RM L54A27 (NTRS 19930089303): 1 in diameter, 15 in long mahogany models launched from a helium gun at Wallops Island, coasting drag from a CW Doppler velocity record (kind=free_flight; no angle of attack measured, `alpha_deg = 0` is a label). The report prints no tabulated coefficients: every `CD0` is read from a hand-faired curve (Fig 6 for models 4, 5 and 1; Fig 4 for models 2, 3 and two subsonic points of model 1), digitised at 0.02 Mach steps (0.01 in M 0.95 to 1.07). Total drag with the flat 0.72 in base (0.518 of the frontal area), on pi d^2/4 = 0.7854 in^2 (exactly the report's S).
* **Variants** (`vehicle=model_N`; the row notes give the nose). The three-fin body is common (fins of 1.8 in chord and 1.8 in span, hexagonal section, geometry.toml). Scored: model 4 (30 deg total-angle cone, 29 rows M 0.84-1.26), model 5 (40 deg cone, 23 rows M 0.90-1.20) and model 1 (spherical segment; 31 rows M 0.70-1.26; the report uses it as the blunt reference nose). `use=reference`: models 2 and 3 (flat faces, 29 rows each: no NoseShape equivalent). Models 6 and 7 (spiked) not digitised.
* **Reynolds** `reynolds` = the Fig 3 line (5.8e6 at M 0.7 to 11.2e6 at M 1.3) on the 15 in body length: per metre = Re / 0.381 m. The body length is not printed (15 in from the Sta 15.00 base to the cone tips at Sta 0.41 / 0.706 is slightly less for the cones; the Re figure is the report's on "body length") and the Re of each flight is not identified.
* **Uncertainty.** 0.01 in CD for every row: the report's stated accuracy (CD +-0.01, M +-0.01; a probable error, not a formal sigma). The digitising error (0.003) is smaller. The Mach error of +-0.01 is worth +-0.03 in CD on the steep part (M 0.96-1.04) and is NOT included, so deviations in the steep transonic rise are expected to look larger than the stated uncertainty.
* **Judgement calls.** (i) Model 1 is scored with an `elliptical` nose of the cap's length and diameter (a fineness-0.34 ellipsoid is the nearest NoseShape to the sphere cap of length 0.205). (ii) Rows where the curves of models 1 and 5 lie within a pixel (M 0.83-0.88, CD 0.33-0.40) use one line for both (flagged in the notes, the digitiser started model 5 at M 0.90 for this reason). (iii) The aft body is rebuilt from the printed Table I ordinates as conical transitions; the 1.12 in and 0.824 in cone lengths are the printed ones. (iv) The 30 deg cone (model 4) has higher subsonic drag than the 40 deg cone (0.316 to 0.325 against 0.30 to 0.31 at M 0.84-0.95) and then the lowest drag at M >= 1.1: the digitiser flags this reading, which follows the report's text.
* **Geometry gaps** (see geometry.toml): model 3's modified forebody and the flat faces (reference); the 7 degree angle break at the base of the cone; fin sweep (scaled 44 to 45 degrees, tip offset 1.74 in), the fin material and a possible rounded fin edge are unknown; laminar flow over part of the body is not modelled (surfaces smooth and lacquered; the transition state is not stated).


## Split assignment

Report NTRS 19930089303; category A, 5th: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA RM L54A27 (30-deg and 40-deg cones on a finned body, free flight)

## Citation
Piland, Robert O.; Putland, Leonard W.: *Zero-Lift Drag of Several Conical and Blunt Nose Shapes Obtained in Free Flight at Mach Numbers of 0.7 to 1.3.* NACA Research Memorandum L54A27. National Advisory Committee for Aeronautics, Langley Aeronautical Laboratory, Langley Field, Va., March 23, 1954 (declassified October 14, 1957; tests: Langley Pilotless Aircraft Research Station, Wallops Island, Va., helium gun).
NTRS record: https://ntrs.nasa.gov/citations/19930089303
PDF used: `https://ntrs.nasa.gov/api/citations/19930089303/downloads/19930089303.pdf` (15 pages; printed page = PDF page - 1).

## Suitability
Suitable for the transonic drag of a slender finned body with 30 and 40 deg (total-angle) cone noses, Mach 0.7-1.3 (the faired cone curves actually span M 0.84-1.27), smooth lacquered mahogany model, flat base, three fins. Limited by: small models (1 in dia, Re 6e6-11e6), hand-drawn faired curves (no raw points printed), accuracy only +-0.01 in CD and +-0.01 in M (so about +-0.03 in CD on the steep part of the transonic rise), no angle-of-attack data. The report contains no tabulated drag coefficients.

## What was digitised
| Figure | PDF page | content | used |
|---|---|---|---|
| Fig. 1 | 8 | model sketches, dimensions | geometry.md |
| Table I | 7 | body ordinates | geometry.md |
| Fig. 3 | 11 | Reynolds number vs Mach (straight line, 12e6 full scale) | Re column: Re = 5.84e6 + 8.87e6 (M-0.7), fitted to the drawn line (5.8e6 at M 0.7, 11.2e6 at M 1.3; text says 6e6 and 11e6) |
| **Fig. 6** | 14 | **CD vs M for models 1, 4, 5 (spherical segment, 30 deg cone, 40 deg cone)** | **digitised: models 4 (29 rows), 5 (23 rows), 1 (31 rows)** |
| Fig. 4 | 12 | CD vs M for models 1, 2, 3 | models 2, 3 (29 rows each) and two subsonic points of model 1 (M 0.70-0.72), cross-check of model 1 (agrees with Fig. 6 within 0.002) |
| Fig. 5 | 13 | models similar to 1-3 on a different body (ref. 1) | not used (different test body) |
| Fig. 7 | 15 | CD vs M for models 1, 6, 7 (spiked) | not digitised (curves overlap model 1 within about 0.02; not cones) |

Models 4 (30 deg) and 5 (40 deg) are the requested cone configurations; model 1 (spherical segment), 2 and 3 (flat faces) are the same body with different noses and are included only as labelled extra series (`notes` begins with `model N:`). Filter on `model 4` / `model 5` for the cone data.

## Digitising method
* Pages rendered with pypdfium2 at 5x (2840 x 3730 px for the portrait figure pages). Fig. 6 grid lines (0.05 steps in both CD and M, 13 x 14 lines) were located by line detection; tilt and offset of the hand-gridded scan were corrected locally: M = 0.8 + (x - 659)/3088, CD = (2675 - y)/3070 + 0.0034 (reduced to +0.002 at M 1.27, from the 0.30 and 0.55 grid lines) in subsonic/transonic parts, and CD = 0.50 + (y_grid - y)/3068 referenced to the local 0.50 grid line for M >= 1.05.
* Curves are three faired lines (solid, short dash, long dash) with no symbols. Curve centre-lines read with column/row run detection (gridlines excluded) and by eye on 4x crops with 25-px grid. Curves 1 and 5 lie within a pixel of each other for M 0.83-0.88 and CD 0.33-0.40 (the steep part) and cannot be separated; in those ranges the same line was used for both (flagged in `notes`) - model 5 rows start at M 0.90 for that reason.
* Model 5's short-dashed curve ends at M about 1.21 (merges with a grid line and a label arrow); model 4's long-dashed curve ends at M 1.265, model 1 at M 1.27 - no values above these Mach numbers were read.
* Rows: models 4/5/1 resampled onto M steps of 0.02 (0.01 inside M 0.95-1.07 where the curves are steep) from the digitised centre-line points (51/55/54 points read). Total 141 rows (29/23/31/29/29 for models 4/5/1/2/3).
* Estimated digitising error: CD +-0.003 (line width, +-3 px = 0.001; local grid offsets), M +-0.003; in the steep part (M 0.96-1.04) the curve is vertical to within the reading error so assignment of a given CD to a Mach number is +-0.005 and the three curves cross there (assignment of overlapping curves is approximate).

## The report's own stated accuracy (printed p.3)
CD +-0.01, M +-0.01 (printed as "CD +-0.01, M +-0.01"). `uncertainty` = 0.01 in CD for every row (this is the report's probable-error limit, not a formal 1-sigma). The Mach uncertainty of +-0.01 on the steep rise (dCD/dM about 3) is worth +-0.03 in CD there and is not folded into `uncertainty`. Digitising error (0.003) is smaller and not added.

## Caveats
* Total drag (CD with base included): flat base, 0.72 in dia, 52 % of frontal area; no jet; no sting or tail nut (free flight, coasting after helium-gun launch, so power-off).
* Free flight at essentially zero lift; deceleration from CW Doppler velocity record differentiated, atmosphere by radiosonde; fin-stabilised (3 fins, 1.8 in chord, 1.8 in exposed semispan). The fin drag is part of the CD.
* Laminar/transition state not stated. Model surfaces: smooth mahogany with clear lacquer. Re 6e6 (M 0.7) to 11e6 (M 1.3) on body length (about 15 in = 1.25 ft; length not printed). Mach number scatter of 0.01 stated (see above).
* The models fly only up to M 1.3 (peak), so M > 1.26 is not reported for CD in these figures.
* The cone models 4 and 5 are shorter than model 1 (tips at Sta 0.41 / 0.706 vs Sta 1.325 for the sphere cap); the report compares them at identical body and fins.
* Reading trend caution: the 30-deg cone (model 4) has HIGHER subsonic CD (0.316-0.325 at M 0.84-0.95) than the 40-deg cone and the spherical nose (0.30-0.31), then rises earlier through M 1 and settles lowest at M >= 1.1 (0.479 at M 1.26 vs about 0.50 for model 5 at M 1.21 and 0.527 for model 1 at 1.26); the text notes that model 4 "seems to be reaching its peak drag at a lower Mach number than model 5".
