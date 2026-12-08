# NACA RM L52J23a (Coletti 1952): NACA RM-10 missile with fins, Mach 1.62

**Split:** training

## Registry notes

* Report: NACA RM L52J23a (NTRS 19930090422), wind tunnel (Langley 9-inch supersonic tunnel), 0.050-scale model on a sting with a sting shield to the base. ONE Mach number, 1.62; Re = 2.66e6 on the body length (7.325 in), `reynolds` = 2.66e6 / 0.18606 m = 1.43e7 per metre. Fins rolled 45 degrees to the pitch plane (Bowshock's 4 evenly spaced fins do not depend on roll). The three sting shields (d_s/d_b = 0.49, 0.72, 0.99) are tagged `sting_shield_ratio=`.
* `Xcp_cal` (Fig. 4, centre of pressure from Cm/CL as the report derives it): the digitised symbols at each alpha (|alpha| 1-5 degrees); `alpha_deg` is the absolute value of the measured alpha (fins at 45 degrees roll make the model symmetric in alpha; the sign is kept in the notes). Each measured alpha is its own row (negative and positive alpha are repeated measurements). The report notes that small-alpha values are sensitive to errors in Cm and CL; the digitiser's 0.10-0.15 cal is the uncertainty.
* `CNa` (alpha = 0): NOT printed in the report. Derived by the digitiser as CL_alpha(0) + CD_F(0) (CN = CL cos(alpha) + CD sin(alpha)) from a linear fit of CL at alpha -1, 0, 1 degrees (Figs. 2 and 3). I checked from `raw.csv`: for d_s/d_b = 0.72, (0.164 + 0.182) / 2 = 0.173 per degree = 9.91 per rad, plus CD_F = 0.176 gives 10.09; the +-2 degree fit gives 10.28 + 0.176 = 10.46. The CL curve is nonlinear (concave up: CL_alpha about 12 per rad at 4 degrees), so the value depends on the fit range; stated uncertainty 0.35 (3.5 %).
* `CA_nobase` (Fig. 7): fore drag at alpha = 0 (total drag minus base drag; base pressure held at free-stream static pressure) for the three shields. `CD0` (Fig. 7): total drag CD_T = fore + base at alpha = 0 with the base drag measured at representative free-flight base pressure ("no flow through the shield"), for d_s/d_b = 0.49 and 0.72 only (not measured at 0.99). Fig. 2 prints the 0.72 fore drag as 0.176 against 0.181 in Fig. 7 (inside the stated +-0.005): the Fig. 7 value is used (one value per figure and shield; the Fig. 2 CD(alpha = 0) row stays in `raw.csv`). CD_base is not a registry quantity.
* `use=reference`: ALL rows of the d_s/d_b = 0.99 shield (`CNa`, `Xcp_cal`, `CA_nobase`): a shield as wide as the base (diameter ratio 0.99) is the worst support interference of the three (CL_alpha 9 % lower, drag 10 % lower than at 0.72 by the digitised values) and the report does not establish it as free-flight representative; the d_s/d_b = 0.49 and 0.72 drag values agree. The rows are left in the registry for the record.
* **Uncertainty:** digitising combined with the report's stated accuracies (CL +-0.0028, Cm +-0.0022, CD_F +-0.0050, CD_T +-0.0055 on A = 0.2827 in^2): 0.1-0.15 cal for `Xcp_cal`, 0.35 for `CNa`, 0.0055-0.006 for the drag rows. The registry floors (3 % of `CNa`, 0.1 cal of `Xcp_cal`, 0.005 of drag) apply; the stated values are kept in the notes as `u_stated`.
* Not scored (left in `raw.csv`): CL, Cm and CD(alpha) curves of Figs. 2 and 3 and the base drag.
* Geometry gaps: the body past the maximum diameter is three conical frusta along the printed parabola (the registry has no curved transition); the sting shield and its 0.004 in gap, the flush mirror and the exact fin-body juncture (body tapering under the fin root) are not modelled; the fin axial chord 0.875 in (root trailing edge on the base plane) is an uncertain reading (0.83-0.906); the fin tip trailing corner is aft of the body base. The test was at an essentially laminar boundary layer ahead of the fins (Re 2.66e6) where Bowshock assumes turbulent friction.


## Split assignment

Report NTRS 19930090422; category B, 4th: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA RM L52J23a

## Citation
Coletti, Donald E.: *Investigation of the Aerodynamic Characteristics of the NACA RM-10 Missile (With Fins) at a Mach Number of 1.62 in the Langley 9-Inch Supersonic Tunnel.* NACA Research Memorandum RM L52J23a, Langley Aeronautical Laboratory, National Advisory Committee for Aeronautics, Washington, 19 Dec 1952 (declassified 14 Oct 1955; NTRS metadata also lists 1972). 22 PDF pages.
- NTRS record: https://ntrs.nasa.gov/citations/19930090422
- PDF: https://ntrs.nasa.gov/api/citations/19930090422/downloads/19930090422.pdf (local copy /tmp/aero-data/_pdf/naca_l52j23a.pdf)

NOTE on scope: the task brief suggested "Mach 1.49"/"1.5 to 3.5". The report's own title, summary and tests are at ONE Mach number, **M = 1.62**. (1.5-3.5 is the Mach range of the whole RM-10 test programme quoted in the introduction; 1.49 is the lowest Mach of the Lewis 8x6 ft tests, ref. 2 = NACA RM E50D28.) This folder has only M = 1.62.

## Data used (PDF page = figure page)
| Figure | PDF page | Content | Used for |
|---|---|---|---|
| Fig. 1 | 16 | drawing | geometry |
| Fig. 2 | 17 | CL, Cm, fore drag CD_F vs alpha (-4..4 deg), d_s/d_b = 0.72 | CL, Cm, CD rows |
| Fig. 3 | 18 | same, alpha -5..5 deg, d_s/d_b = 0.99 | CL, Cm, CD rows |
| Fig. 4 | 19 | Xcp (calibers from nose) vs alpha, both shields (also Lewis ref.-2 points, not digitised) | Xcp rows |
| Fig. 7 | 22 | total / base / fore drag at alpha = 0 vs d_s/d_b (0.49, 0.72, 0.99) | CD0, CD_base rows |
Fig. 5 (PDF p.20) repeats Fig. 2/3 values at alpha = 2..5 against Lewis data, Fig. 6 (p.21) shows fore drag and an indirectly derived 4-fin drag (body-alone estimate borrowed from another report) - neither digitised. Report has NO tables; all data are plots.

## Digitising method
Pages rendered at 4x (pypdfium2), deskewed (Fig. 2: -0.9 deg, Fig. 3: -0.45 deg, Fig. 4 and 7 small tilts; found by maximising gridline sharpness), gridlines detected automatically for axis calibration (CL/Cm grid every 0.1, alpha grid every 0.5 deg; right-hand CD_F axis 0-0.3). Symbols located by normalised cross-correlation with templates taken from the legend (circle/square/diamond), checked by an overlay of the converted points on the plot (agreement within a few px). Overlapping symbols were resolved by hand from zoomed crops (Fig. 4, Fig. 7 at 0.99).
Points: Fig. 2: 9 x 3 = 27; Fig. 3: 11 x 3 = 33; Fig. 4: 18 Xcp; Fig. 7: 7 values -> total 87 rows including 2 derived CNa rows (85 digitised).
Estimated digitising error (1 sigma): CL, Cm +-0.004 (3 px at ~750 px per unit); CD_F +-0.002; Xcp +-0.05 cal from the symbol position, but symbols overlap, so +-0.10 cal (|alpha| >= 3) and +-0.15 cal (|alpha| <= 2); Fig. 7 CD +-0.002, CD_B +-0.001. The data.csv `uncertainty` column combines these with the report's stated accuracies (below).

## Measurement set-up and the report's stated accuracy
- Langley 9-inch supersonic tunnel, continuous closed-circuit, ~9 x 9 in test section, interchangeable nozzle blocks, 11 turbulence-damping screens (rms longitudinal turbulence ~0.14 percent), dew point below -20 F. Free-stream M = 1.62 +-0.01 (maximum variation over the test section). Re = 2.66e6 based on body length (+-0.05e6). A second Reynolds number based on the distance to the fin-body juncture (R_l) is defined in the report but not tabulated.
- 0.050-scale sting-mounted model, forces by the tunnel's external self-balancing beam scales; a sting shield reaches to the model base (gap ~0.004 in, sealed to the balance housing by a rubber boot). Angle of attack by optical system with a flush mirror.
- Accuracies stated: Mach +-0.01; Re +-0.05e6; relative alpha +-0.01 deg; CL +-0.0028; Cm +-0.0022; fore-drag CD_F +-0.0050; base drag CD_B +-0.0010; total drag CD_T +-0.0055 (all on A = 0.2827 in^2).
- Corrections: drag corrected for the static-pressure gradient along the tunnel centre line (same correction applied at alpha != 0); at alpha = 0 the base pressure was held about at free-stream static pressure by adjusting balance-housing pressure (residual error +-0.0005 in CD, included in the totals); for alpha != 0 base pressures measured on the base were not representative of free flight (unsymmetrical flow with the sting), so they were used only to get tare forces and "fore drag" = total drag minus base drag is reported. At alpha = 0 additional runs with the base pressure adjusted to "no flow through the shield" gave representative free-flight base pressures and the total (CD_T) and base (CD_B) drags in Fig. 7.
- Flow: essentially laminar boundary layer over the body ahead of the fins at this Re; transition occurs at the fin-body juncture. Compared with Lewis 8x6 ft data (Re 29.2e6, mostly turbulent) the report finds no significant Re effect on lift, moment and Xcp (the plotted Lewis points are within ~0.2 caliber), but a much larger drag at high Re.

## Caveats
- ONE Mach number only (1.62). Data are NOT free flight: sting interference is quantified by d_s/d_b: increasing d_s/d_b from 0.72 to 0.99 lowers CL-alpha (about 9.9 -> 9.0 per rad from digitised slopes), makes Cm-alpha less negative (-2.2 -> -1.9 per rad), and reduces fore drag ~10 percent (0.176/0.181 -> 0.163). Which shield is "closer to free flight" is not established by the report; d_s/d_b = 0.49 and 0.72 give identical fore/total drag, so those are the best estimates for drag; the 0.72 lift/moment data are probably nearer to the free-flight values than the 0.99 data (inference).
- CL is LIFT coefficient (normal to the free stream), not CN. CN = CL cos(alpha) + CD sin(alpha). CNa derived rows in data.csv use CNa(0) = CL_alpha(0) + CD_F(0); they are derived by me from the digitised CL points (linear fit over alpha = -1..1 deg), NOT printed in the report. The CL-alpha curve is clearly nonlinear (CL alpha ~9.9/rad at 0, ~12/rad at 4 deg).
- Drag/CD rows are FORE drag (base drag excluded: base pressure effectively at free-stream static). `CD0` with "TOTAL ... INCLUDING base" is the only total drag (CD_T = CD_F + CD_B); base drag is positive at M 1.62 (0.047-0.049).
- Small inconsistencies between figures (within the stated +-0.005): fore drag at alpha = 0 for d_s/d_b = 0.72 is 0.176 in Fig. 2 and 0.181 in Fig. 7; for 0.99: 0.163 in both.
- Sign conventions: +alpha gives +CL and negative Cm slope (stable); Cm positive nose-up (inferred). Fins rolled 45 deg to the pitch plane.
- Fig. 3 corner point alpha = -5 (CL = -1.014) lies on the plot frame (partly clipped), so CL(-5) is uncertain to +-0.02.
- The OCR of the text has several digits garbled (e.g. "0.050" model scale sometimes appears as "0.070" in the conclusions; Re "i06"). Numbers above were checked against the page images; the "0.070-scale" in the Conclusions is a typo, summary and Fig. 1 give 0.050.
- Reference length for Cm is body length 7.325 in (confirmed indirectly, see geometry.md).
