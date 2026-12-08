# NACA RM L53J06: wingless fin-controlled missile (two-cone nose, boattail, four delta fins), M 0.50-0.88

**Split:** training

## Registry notes

* **Source.** Burrows and Newman, NACA RM L53J06 (NTRS 19930093747): Langley low-turbulence pressure tunnel in Freon-12, converted to air with the RM L51I11 method, sting-mounted six-component balance, M 0.50, 0.70, 0.80, 0.88, Re = 2.1e6 on the 5 in diameter (17.7e6 on the length), constant. `reynolds` = 2.1e6 / 0.127 m = 1.65e7 per metre. Blockage, sting-deflection and wall-upwash corrections applied by the authors. Measured data (kind=wind_tunnel); every number is read from plots (the report has no tables). Variants (`vehicle=`): `finned` (4 cruciform delta fins, zero deflection, beta = 0) and `body_alone` (fins removed).
* **`CNa`** (alpha_deg = 0): finned: the least-squares slope of CL(alpha) over |alpha| <= 4.8 deg (Fig 12) plus CD0 (CN = CL cos a + CD sin a, so dCN/da = dCL/da + CD), per radian, on pi d^2/4 = 19.635 in^2; body alone the same from Fig 7(a) (very small, 1.1 to 1.4 per rad, quality C, uncertainty 0.4). The report's lift-curve slope rises with alpha (20 to 40 percent higher at 8 to 26 deg), so these are the small-incidence values.
* **`Xcp_cal`** (calibres of d = 5 in from the nose tip). `alpha_deg = 0`: the finned neutral point 6.155 - (dCm/da)/(dCN/da) from the Fig 13 Cm slope (four Mach numbers, window-sensitive +-0.1 cal) and the Fig 15 neutral point at alpha = 0 (M 0.5 and 0.88): both are kept as separate rows (repeated measurements of the same quantity). `alpha_deg` = 4, 8, 12: total-force centre of pressure 6.155 - Cm/CN at M 0.5 and 0.88 from the faired CN and Cm curves, scored; 16, 20, 24 deg: `use=reference` (nonlinear range, digitiser quality C at and above 20 deg). No body-alone Xcp: the body-alone normal force near alpha = 0 is too small for a meaningful centre of pressure.
* **`CA_nobase`** (alpha 0, pi d^2/4): CD at alpha = 0 = CA, with the report's adjustment to free-stream static pressure at the base (base-pressure force removed; for the body alone, also sting-tare extrapolated to zero sting area). No `CD0` rows (all CD0 rows of the digitiser are the same base-corrected value). **Finned `CA_nobase`**: the base pressure behind the fins was not measured (leakage around the fin pivot shafts) so the adjustment applied to the finned data is undocumented; the finned CD0 (0.083 to 0.107) is not larger than the body-alone CD0 (0.067 to 0.097) at M <= 0.8, which the digitiser flags as inconsistent (probably the base treatment, the 0.026 in fin-body gap or the pivot leakage). They are scored with a stated uncertainty raised from 0.007 to 0.02 [judgement call].
* **Not scored / left in raw.csv:** CN, Cm, CD at alpha 4 to 24 deg (not registry quantities), the Cm(alpha = 4) of the body alone.
* **Uncertainty.** The digitiser's: CNa 0.25 (finned) and 0.4 (body alone) per rad, Xcp 0.08 to 0.12 cal, CA 0.006 to 0.007; floors raise Xcp to 0.1 and CNa to 3 percent where larger. The report's stated repeatability (maximum variation from the faired value, percent of the maximum coefficient: +-3 CL, +-1 CD, +-1 Cm) is not in the column.
* **Geometry gaps** (see geometry.toml): sting in the open base (area 0.26 of the maximum); the fin is moved forward 0.323 in (the real TE is 0.323 in behind the body base; the registry needs the fin on the body); body radius at the fin TE used as the fin root radius (the 60 deg LE sweep becomes 56.7 deg, exposed area, span and tip radius are the printed ones); the asymmetric double wedge with the maximum thickness at 70 percent chord (double_wedge used, thickness = planform mean 0.197 in); the 0.026 in fin gap and pivot leakage; the stepped nose and the blend are conical transitions. A real peculiarity: the fins sit entirely on a boattail and are very large against the base (semispan 4.05 in against a base radius of 1.28 in), a strongly non-slender fin/body combination.
* **Other.** Freon-12 (gamma 1.13) converted to air: the conversion's own uncertainty is not stated. Mach 0.88 is close to the tunnel choke (0.92). Only the dH = dV = 0, beta = 0 data are digitised.


## Split assignment

Report NTRS 19930093747; category A, 6th: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA RM L53J06 (Burrows & Newman, 1954)

## Citation
Burrows, Dale L.; Newman, Ernest E.: *Wind-Tunnel Tests of a Model of a Wingless Fin-Controlled Missile to Obtain Static Stability and Control Characteristics Through a Range of Mach Numbers from 0.5 to 0.88.* NACA Research Memorandum RM L53J06, National Advisory Committee for Aeronautics, Langley Aeronautical Laboratory, Langley Field, Va., April 12, 1954 (tests: Oct. 1953; originally CONFIDENTIAL, declassified). NTRS ID 19930093747.
URL: https://ntrs.nasa.gov/citations/19930093747
Local file: /tmp/aero-data/_pdf/19930093747.pdf (64 PDF pages; the printed report page number = PDF page - 2).

## Measured data type
MEASURED, wind tunnel: Langley low-turbulence pressure tunnel with Freon-12 as test medium (text p.5; coefficients and Mach numbers converted from Freon-12 to equivalent air values by the method of NACA RM L51I11 - Von Doenhoff & Braslow). Sting-mounted six-component internal strain-gage balance. No free-flight data. No simulations used.

## Test conditions (from report text)
- M = 0.50, 0.70, 0.80, 0.88 (OCR text prints "0.10" for 0.70; the figure legends and captions give 0.70). Choke ~0.92.
- Reynolds number about constant at 2.1e6 based on maximum body diameter (5 in) = 17.7e6 based on missile length (42.234 in) at all Mach numbers (stagnation pressure below atmospheric, adjusted to keep the load nearly constant). In per-foot terms Re/ft = 2.1e6/(5/12 ft) = 5.0e6 per ft (DERIVED). The `reynolds` column in data.csv is Re on body diameter.
- alpha range -16 deg to +26 deg (to 26.5 in the figures), beta = 0 for all digitised data, fin deflections dH = dV = 0 for the digitised data (dH = 0,-2,-4,-6 and dV roll deflections, sideslip -7..4 deg also exist in the report but are not digitised).
- Transition: stability tests were made with the body smooth and the fins rough (1/4-in carborundum band 0.010-0.012 in near the LE, both surfaces). Roughness-on-body-and-fins check (Figs. 5, 6): no appreciable effect on the characteristics, so the data should represent turbulent boundary-layer (flight) Reynolds-number behaviour (report conclusion, p.7).
- Stated accuracy/repeatability (text p.5): maximum variations from the mean faired value in percent of the maximum value of the coefficient: +-3 for CL, +-1 for CD, +-1 for Cm, +-1 for CH(fin hinge moment), +-2 for CNF.

## Corrections applied by the authors (p.6)
- Blockage corrections of Herriot (NACA Rep. 995) to all coefficients, Mach numbers and pressures.
- Angle of attack corrected for sting/support deflection under load and for tunnel-wall upwash (Katzoff & Hannah, NACA TN 1748).
- **Longitudinal force adjusted so as to correspond to freestream static pressure acting on the base** (i.e. base-pressure drag REMOVED from CD/CA; the adjustment is by the measured base pressure). For the finned model the base pressure is not presented ("leakage around the fin pivot shaft") so the size of the adjustment on the finned data is not documented.
- Sting tare: three sting sizes, extrapolated to zero sting area; only drag, lift and base pressure needed tare corrections, and only for the body-alone (no fin) model (the finned model used the same sting without a documented tare).
- Freon-12 to air conversion.
- Power: no propulsion; "power off". Base is open (annular), sting enters the base.

## Table/figure numbers and PDF pages used
| item | figure | PDF page | used for |
|---|---|---|---|
| model drawing, dimensions | Fig. 2(a), 2(b) | 17, 18 | geometry.md |
| model description, tests, corrections | text | 6, 7, 8 (printed pp.4-6) | geometry/source |
| body alone CL, Cm, CPB, CD vs alpha (M=0.5,0.7,0.8,0.88) | Fig. 7(a)-(d) | 25, 26, 27, 28 | body-alone CNa, CD0, CA, Cm(4) |
| finned CL vs alpha, dH=0..-6 (4 pages, one per M) | Fig. 12(a)-(d) | 36, 37, 38, 39 | finned CNa, CN(alpha) |
| finned Cm vs alpha | Fig. 13(a)-(d) | 40, 41, 42, 43 | neutral point slope, Cm(alpha), Xcp |
| Cm vs CN with CP semicircular scale | Fig. 14 | 44-47 | cross-check only (not digitised) |
| centres of pressure for max pitch deflection, neutral point vs alpha (M=0.5 and 0.88) | Fig. 15 | 48 | neutral point at alpha = 0 |
| finned CD vs alpha | Fig. 16(a)-(d) | 49, 50, 51, 52 | CD0 (CA), CD(alpha) |
Report-printed numerical tables of coefficients: NONE (Table I is only an index to the figures). All numbers in data.csv are read from plots.

## How digitised
Pages rendered with pypdfium2 at 4x (and 6x/8x for the near-alpha=0 regions) and cropped; pixel positions of symbol centres (the small dot at the middle of each symbol) or of the faired curve were read visually against the printed grid; every plot has its own tilted zero line (scan skew up to ~1.3 deg on the Cm pages) and offset families (each delta_H curve has its own zero line, so one grid serves four curves), so each reading is referenced to the local zero line and to the heavy alpha = 0 vertical line, with scales taken from the grid line spacing (Fig. 12: 74.8 px per 2 deg at 4x and 148 px per unit CL; Fig. 16: 419-453 px per unit CD depending on the page; Fig. 13: 0.2 Cm per 102-104 px at 4x). Faired-curve values at alpha = 4, 8, 12, 16, 20, 24 deg were interpolated between neighbouring symbols. A second pass overlaid the converted points on the original plots (CL M=0.5, 0.88; CD M=0.5, 0.88; Cm M=0.5, 0.88): all lie on the faired curves (within the circle marker ~ +-0.01 CL, +-0.01 CD, +-0.02 Cm).
Number of data rows: 82 (finned: CNa x4, neutral point x6 (4 from Cm slope + 2 from Fig. 15), CD0 x4, CA x4, and CN, Cm, CD, Xcp(alpha) at alpha = 4..24 deg (6 alphas) for M = 0.50 and 0.88 = 48 rows; body alone: CNa x4, CD0 x4, CA x4, Cm(alpha=4) x4).
Digitising error: about +-0.3 % to +-0.5 % of axis span for symbol positions (CL +-0.015, CD +-0.005, Cm +-0.005 for near-zero values at scale 8x; larger for the far-alpha faired-curve reads: CL +-0.03 to 0.05, CD +-0.02 to +-0.04, Cm +-0.05 to +-0.1 at alpha >= 20 deg). Data scatter of the plotted symbols about the faired curves (the dominant error for the slopes, residual standard deviation ~0.023 in CL) gives +-4 to 5 % on CNa. Uncertainty column values combine these.

## Definitions and sign conventions
- CN: normal force coefficient on A = 19.635 in^2 (positive for positive alpha); CL = CN cos(alpha) + CX sin(alpha) with CX the longitudinal-force coefficient (positive forward, i.e. CX = -CA): CL = CN cos(alpha) - CA sin(alpha), CD = CA cos(alpha) + CN sin(alpha). Values in data.csv: CN = CL cos(alpha) + CD sin(alpha) and CA = CD cos(alpha) - CL sin(alpha) were computed from the digitised CL and CD. At alpha = 0, CA = CD, CNa(per rad) = dCL/dalpha + CD0.
- CNa in data.csv is PER RADIAN (state repeated in every note). dCL/dalpha per degree for the finned model: 0.0934, 0.0922, 0.0943, 0.0859 for M = 0.50, 0.70, 0.80, 0.88 (LS fits to the digitised CL(alpha) over |alpha| <= 4.8 deg; the report shows the CL curve slope increasing with alpha, "lift curves with increasing slope", so these are the near-zero slopes; slopes at alpha 8-26 deg are 20-40 % higher). The Mach trend (lower slope at 0.88) is within about 2 sigma of the reading uncertainty; the report states that lift is "not affected much by Mach number".
- Xcp_cal_from_nose: calibers (body diameters, d=5 in) from the nose tip, positive aft. For rows with alpha_deg = 0, the value is the NEUTRAL POINT (centre of the linear normal-force increment), obtained from dCm/dCN (Fig. 13 slope at constant dH), or read from Fig. 15 (where it is plotted vs alpha, calibers from nose). For alpha >= 4 deg the value is the total-force centre of pressure 6.155 - Cm/CN (sensitive: an error of 0.01 in Cm at CN = 0.4 gives 0.03 cal). Report text: centre of pressure within 5.6-6.5 cal for the dH = +-6 limits and near 6.15 for dH = 0; neutral point varies about 1 calibre over the alpha range; Mach has only a slight effect.
- Moment reference 6.155 cal; Cm positive nose-up.
- CD0: the report does not use that name; it is CD read at alpha = 0 (flat minimum region of the CD-alpha curves at |alpha| < 3 deg; the CD minimum near alpha = -1..+1 deg). Base drag removed (base pressure force adjusted to freestream static); fin leakage; fins rough; so CD0 is a "forebody + fins at base pressure = p_inf" drag (to which a base drag = -CPB * A_base/A with A_base/A = 0.26 would have to be added to get total drag).
- Body-alone base pressure coefficient at alpha = 0 (Fig. 7(c), read at 1.5x render, +-0.005): about +0.0125 (M=0.5), +0.0125 (0.7), +0.019 (0.8), +0.026 (0.88), i.e. base pressure slightly ABOVE static (sign as plotted, not independently verified): the base-pressure adjustment in the body-alone CD is therefore small (|dCD| < 0.01).

## Caveats
1. All values are read from small scanned plots (OCR/text extraction cannot be used for figure values). Verdict on quality: **B for finned CD0, CL slopes and alpha tables at M=0.5 and 0.88; C for body-alone CNa and Cm (scatter of +-0.02 CL near alpha=0), for the Cm-slope-based neutral points (window-sensitive +-0.1 cal), and for all alpha >= 20 deg values**.
2. The body-alone normal force at small alpha is very small (CNa ~ 1.1-1.4/rad, with Munk moment slope dCm/dalpha ~ +0.15/deg about the 6.155-cal reference), so no meaningful body-alone Xcp is given; body-alone CNa is uncertain by about +-0.4 and the Mach trend is unresolved.
3. Apparent inconsistency to be aware of: finned CD0 (0.083-0.107) is NOT larger than body-alone CD0 (0.067-0.097) at M <= 0.8 even though the fins add skin-friction and wedge wave drag; the difference of base-pressure handling (body alone: measured base pressure and sting tare; finned: base pressure inside the model unavailable because of leakage around the pivot) or the 0.026-in fin/body gap may be responsible. The report does not discuss this. Treat CD0 differences between the two configurations with caution (+-0.02).
4. Sting interference: body-alone tare corrected from three sting diameters; finned data had no documented sting tare; the sting diameter relative to the 2.553-in base is not given in the text (see photographs Fig. 3, not measured).
5. Freon-12 test medium (gamma = 1.13) converted to air; the conversion has its own uncertainty (not stated).
6. Fin hinge gap and leakage path (0.026-in gap, 0.021-in clearance around the pivot shaft) may affect fin-on-body interference lift.
7. Model not a conventional unfinned-model-rocket: fins are at the base of a boattail, very large relative to the base (semi-span 4.05 in vs. body base radius 1.28 in) and the model has a flared 4.5-deg boattail; neutral point ~6.15 cal is only 0.2 cal aft of the moment reference.
8. Wind-tunnel wall effects: blockage and upwash corrections were applied; at M = 0.88 (choke at ~0.92) and high alpha, residual wall/choking influence is possible but not quantified in the report.
9. Only dH = 0, dV = 0, beta = 0 data digitised; the Fig. 12-16 families with fin deflections (-2,-4,-6 deg), Fig. 15 pitch-deflection centre-of-pressure boundaries, Figs. 5/6/9-11/17-21 (fin loads, roughness, sideslip, roll/lateral) were not digitised. Cmq and Clp: not available (static tests only).
