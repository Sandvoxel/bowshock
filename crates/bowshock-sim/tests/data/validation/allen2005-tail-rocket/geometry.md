# NASA/TM-2005-213541 (Allen 2005) strake/tail missile model: geometry

Body + 4 in-line cruciform tail fins (+ optional strakes). All lengths in inches, measured from the nose tip (MS = model station). Model was a thin shell around the Langley Remote Control Missile Model; tested at M 0.6-4.63. "Rocket-like" configurations of interest: **config 3 (SN-noS-T = small nose, no strakes, 4 tails)** and **config 6 (body alone)**. Strake variants (1, 2, 4, 5) and the large-nose variant (7) are also in `data.csv`; configuration labelled in each row's notes.

## Configurations (printed, Config code table p.5 and Fig. 5)
| cfg | nose | strakes | tails | code |
|---|---|---|---|---|
| 1 | small | long | on | SN-LS-T |
| 2 | small | short | on | SN-SS-T |
| 3 | small | off | on | SN-noS-T |
| 4 | small | long | off | SN-LS-noT |
| 5 | small | short | off | SN-SS-noT |
| 6 | small | off | off | SN-noS-noT (body alone) |
| 7 | large | short | on | LN-SS-T |

## READ FROM REPORT (printed numbers: Fig. 6, 7, 8, 9 and text pp. 3-9)
**Body (Fig. 6; sums check to 42.528)**
- Overall length L = 42.528 in (MS 0 to 42.528); max diameter D = 3.150 in; L/D = 13.50.
- Nose: 6.293 in long (MS 0-6.293), ending at diameter 2.694 in (radius 1.347). Nose-tip is sharp (as drawn). Nose/shoulder junction is a visible slight corner, not tangent-blend.
- Cylinder, D = 2.694 in: MS 6.293-13.703 (7.410 in).
- Conical transition ("cone frustum", flare): MS 13.703-17.578 (3.875 in long), diameter 2.694 -> 3.150 in (half-angle = atan(0.228/3.875) = 3.37 deg).
- Main cylinder, D = 3.150 in: MS 17.578-41.157 (23.579 in).
- Boattail: last 1.371 in, MS 41.157-42.528, diameter 3.150 -> 3.040 in (printed 'about 2.3 deg'). Base diameter 3.040 in. Base: model is hollow; internal diameter bevelled to the OD at the base so the cavity pressure acts over the whole base area; axial force is corrected to free-stream static pressure on the base (so CAF excludes base drag).
- Alternate (large) nose, config 7: 7.364 in long ogive-like nose to the full D = 3.150 in at MS 7.364, then cylinder to MS 17.578 (10.214 in). No frustum.
- Reference area Aref = 0.0541 ft^2 (= 7.79 in^2 = pi/4 * 3.15^2, max cross-section). Reference length for moments = D = 3.150 in.
- Moment reference point: body centreline, MS 23.387 in (7.425 cal from nose; 55 % of body length). The internal balance centre is MS 29.577 in; data were transferred 6.19 in upstream.
- Transition grit near the nose (1 in or 1.2 in aft of tip), strake LE and tail LE (see source.md).

**Tail fins (Fig. 9, Nomenclature)**: 4 fins at 0/90/180/270 deg (cruciform, in-line with the strakes); at roll phi = 0 two fins are in the vertical plane, two in the horizontal.
- Planform: trapezoid, root chord Cref = 1.992 in (MS 39.165 at root leading edge to MS 41.157 at root trailing edge; root TE coincides with the start of the boattail, MS 41.157). Tip chord 1.213 in. Exposed span Bref = 1.953 in (from the body surface, radius 1.575 in, to the tip).
- Tip leading edge is at MS 39.165 + 0.779 = 39.944 (offset = 1.992 - 1.213, dimension implied by the printed values); tip chord ends at MS 41.157, so the trailing edge is unswept and the leading edge is swept (tan Lambda_LE = 0.779/1.953 -> 21.7 deg). TE straight (perpendicular to root) as drawn.
- Planform area Sref = 0.0217 ft^2 = 3.125 in^2 (printed); the printed trapezoid gives (1.992+1.213)/2 x 1.953 = 3.130 in^2 (consistent).
- Section: thin, sharp, symmetric faceted (hexagonal-looking) profile, max thickness 0.110 in (5.5 % of root chord) as drawn: leading wedge from the LE to the station 0.779 in from the root LE (tip LE line, vertical), a flat of constant thickness, trailing wedge; Fig. 9 side view shows the thickness tapering from 0.110 in at the root to a sharp edge at the tip. Small radius 0.005 in on nominally sharp LE/TE.
- Hinge line (fin rotation axis, fin-balance centre): MS 40.259 (printed), i.e. 1.094 in aft of root LE (0.55 of root chord). Zero deflection in all rows in data.csv (finset 1, baseline).
- Gap between fin root and body: nominally 0.020 in. Fin-root base block 0.630 in x 0.400 in drawn at the root (balance mount line; internal).
- Fin radial station: root at body radius 1.575 in, tip at 3.528 in radius (+0.020 in gap) ([COMPUTED] 1.575 + 1.953).

**Strakes (Fig. 7, 8; present in cfg 1, 2, 4, 5, 7 only)**: 4 cruciform strakes in-line with the tails, 0.100 in max thickness (flat double-wedge, drawn), height 1.173 in. Long strake (printed): length 17.467 in, MS 19.040 -> 36.507; LE swept back 1.000 in (root-to-top), 13.191 in constant-height top edge, TE swept 1.000 in. Short strake (printed): length 9.592 in, MS 19.040 -> 28.632; 3.040 in top edge, 1.000 in LE and TE tapers. Mounting pads (printed: 0.500 in wide, 0.150 in high, 2:1 elliptical ends, starting MS 17.828, about 6.3 in long long-strake-length pad scaled from Fig. 8 not stated) stay on cfg 1, 2, 4, 5, 7; removed for strakes-off cfg 3, 6.

## NOSE SHAPE: NOT TABULATED IN THE REPORT -- digitised
The report gives no equation or ordinates (only the length 6.293 in and radius 1.347 in; Fig. 6 shows the outline). The outline was digitised from Fig. 6 (page 38 of report = PDF p. 42) at 8x render, radius calibrated to the printed 2.694 in diameter, tip at the leftmost dark pixel. Ordinates (x from tip, r radius, in), +-0.03 in:

| x | 0.5 | 1.0 | 1.5 | 2.0 | 2.5 | 3.0 | 3.5 | 4.0 | 4.5 | 5.0 | 5.5 | 6.0 | 6.293 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| r | 0.218 | 0.381 | 0.519 | 0.653 | 0.762 | 0.871 | 0.969 | 1.061 | 1.143 | 1.225 | 1.293 | 1.333 | 1.347 |

Shape judgement [ASSUMED from fit]: the outline is *less full* than a 6.293 in tangent ogive (tangent ogive for L=6.293, R=1.347 would exceed the drawing by up to 0.12 in at 3.4 in). It is represented to 0.016 in rms by a secant ogive of radius rho ~ 22 in (8.1 D; range 21-23 in depending on tip-x) with a shoulder angle slightly below tangency; a Haack (Von Karman) nose of the same L/R also fits within about 0.015 in rms. Fineness ratio L/d(nose) = 6.293/2.694 = 2.34 on the 2.694 in nose diameter (2.0 on 3.15 in D).

## ASSUMED / not in the report
- Nose analytic shape (secant ogive, rho ~ 22 in, or digitised table above); exact tip bluntness (sharp as drawn).
- Fin cross-section details (facet widths) as read from the Fig. 9 bottom view: LE wedge 0.779 in, flat ~0.63 in at the root, TE wedge ~0.58 in at the root; thickness taper to the tip from the Fig. 9 side view. Treat as approximate; max t = 0.110 in is printed.
- Strake leading/trailing edge details from Fig. 7 are scaled by eye.
- Surface roughness: transition grit only (see source.md); balances/gaps 0.020 in, grit strips are not modelled.
