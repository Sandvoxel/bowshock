# NACA RM SL56A30 (Fischetti 1956): 0.15-scale NAA 255-inch fin-stabilised external store, transonic wind tunnel, M = 0.6-1.2

**Split:** training

## Registry notes

* Wind-tunnel data (Langley 8-ft transonic tunnel M 0.6-1.03 and 8-ft transonic pressure tunnel, sting-mounted 0.15-scale model, strain-gage balance), NACA RM SL56A30 (NTRS 20050028473). Fins: yes (basic 4 fins AR 1.82, larger 4 fins AR 2.41) and the body alone. All values are read from the single summary figure (Fig. 12): faired curves versus Mach, not individual test points. Mach 0.6 to 1.2 (body alone to 1.03 for Xcp, 0.975 for drag). Quantities: `CNa` (30 rows), `Xcp_cal` (41), `CA_nobase` (23); 68 scored, 26 `use=reference`.
* Variants (rows carry `vehicle=`): `basic_store` (body + 2 lugs + 4 fins, original nose fairing), `larger_fins` (AR 2.41, corrected nose fairing), `body_alone` (no fins, no lugs).
* `CNa` (per radian on the max cross-section 19.2 in^2, `alpha_deg = 0`): the digitiser's CL_alpha + CD0 per radian (wind to body axes: dCN/dalpha = dCL/dalpha + CD at small alpha). The report gives only lift; the Fig. 12 ordinate is unlabelled and the digitiser inferred a x10 per-degree scale from the CL(alpha) plots (Fig. 6a/8a slope 0.042-0.045 per degree: INFERENCE, a scale error would be a 100 % error on every `CNa`; I did not re-verify it). The report calls the slope 'averaged between -2 and +2 deg' and notes the CL curve is non-linear near M = 1 (lugs and body), so near-sonic values are not alpha -> 0 limits. For the larger fins CD0 is not separately readable and the basic-store CD0 is assumed (<= 0.02 per rad).
* `Xcp_cal`: Fig. 12 centre of pressure x/L (dCm/dCL at low lift, positive forward of the CG at station 15.75 in, L = 37.5 in), converted by the digitiser to calibres of d = 4.948 in from the nose; `alpha_deg = 0`.
* `CA_nobase`: the zero-lift drag (wind axes, = CA at alpha 0) 'adjusted to free-stream static pressure at the base' (report p.4: base pressure drag removed; the base is a small annulus, 0.043 of the frontal area, around the sting; the removed term CDb is -0.003 to +0.010 per Fig. 4). Sting interference is not corrected. Includes the lugs (basic store, probably larger fins) and fins.
* **`use=reference` rows:** (1) all rows at M = 1.05, 1.10, 1.15: the 8-ft transonic tunnel is limited to M <= 1.03 and the pressure tunnel starts at 1.2, so the report's curves there are an arbitrary fairing (report p.6); (2) all `Xcp_cal` of the body alone: the cp (-7 to -11.5 cal, i.e. 35-55 in ahead of the nose) is a ratio of a near-zero moment slope and a near-zero lift slope, a poorly conditioned quantity with a far-forward value no body-alone model can be expected to match. The owner may re-tag either.
* **Uncertainty:** digitising plus the report's stated balance accuracy (CL +-0.02, CD +-0.010 at best), as set by the digitiser: `CNa` 0.1-0.12 per rad, `Xcp_cal` 0.15-0.4 cal, `CA_nobase` 0.006-0.03 (transonic rise). The registry floors are not binding except where 3 % of `CNa` exceeds the stated value (none).
* `reynolds`: the digitiser's Re on the reference length L = 37.5 in (read from Fig. 3, +-0.1e6) divided by 0.9525 m.
* Geometry gaps: see `geometry.toml` (sting not modelled; Table I afterbody approximated by five linear transitions and the nose by a tangent ogive; the lugs are represented as rail buttons; the finned variants continue the body 1.70 in past the cut-off base (to the lofted 38.25) so the fin root fits on the body, which adds a little skin and lift of a body that was not there; the nose fairing of the basic store and body alone is the original (slightly different) one; larger-fin tip chord 1.12 from the printed taper ratio).
* Judgement calls and observations: the store is a blunt (0.227 in tip radius), fineness 7.4 (cut) body with a long smooth tail taper and fins aft: not a nose-only dataset, so `CD_nose` does not apply; the drag is `CA_nobase`. The report's Figs. 6-9 (CL, CD, Cm vs alpha at stacked Mach numbers; fixed transition; phi = 0; lugs off) are not digitised. The digitiser's `CD0` notes call the body-alone CD0 'zero-lift drag of the body alone' (no lugs, no fins, sting).


## Split assignment

Report NTRS 20050028473; category A, 8th: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NACA RM SL56A30 (Fischetti, 1956)

## Citation
Fischetti, Thomas L.: *Transonic Wind-Tunnel Tests of the Aerodynamic Characteristics of a 0.15-Scale Model of the North American Aviation 255-Inch Fin-Stabilized External Store (Coord. No. AF-AM-4)*. NACA Research Memorandum SL56A30 (for the U.S. Air Force), National Advisory Committee for Aeronautics, Langley Aeronautical Laboratory, Langley Field, Va. (report text dated January 17, 1956). 
NTRS: https://ntrs.nasa.gov/citations/20050028473 (PDF `/tmp/aero-data/_pdf/20050028473.pdf`, 35 pages; PDF page = report page + 1).

## Measurement type
**Wind tunnel** (static force tests; sting-mounted, six-component balance; only lift, drag, pitching moment were of interest). Langley 8-foot transonic tunnel (M 0.60–1.03; slotted test section, atmospheric stagnation pressure) and Langley 8-foot transonic pressure tunnel (basic store M 0.80–1.2, larger-fin variant M 0.60–1.2; atmospheric stagnation pressure). Angle of attack mostly -4 to 10 deg.

## Tables/figures used (PDF page numbers)
| Item | PDF p. | Use |
|---|---|---|
| Table I (body ordinates) | 11 | printed values -> geometry.md (grade A) |
| Fig. 1 (drawing, fin and lug details) | 12 | fin/lug dimensions, CG station (printed + scaled) |
| Fig. 3 (Reynolds number vs Mach) | 14 | Re column: digitised at the Mach numbers of data.csv, +-0.1e6 |
| Fig. 4 (base chord-force coefficient vs Mach) | 15 | base-drag treatment (read by eye at alpha=0, +-0.002) |
| Figs. 6-9 (alpha, CD, Cm vs CL per Mach) | 17-28 | NOT digitised (stacked/offset multi-Mach plots); used only to check the slope scale of Fig. 12 |
| Fig. 10 (body alone vs alpha) | 29-31 | checked only |
| **Fig. 12 (summary vs Mach: CL_alpha, CD0, centre of pressure x/L)** | **33** | **all data.csv values** |
Text pages used: 5 (corrections/accuracy), 6-9 (presentation, discussion; printed anchor values CD0 ~0.060 at M=0.6 and ~0.29 at M=1.2; static margin 9% L subsonic and 0 at M~1.0 for the basic store; 18% L subsonic and minimum 9% near M=1.0 with larger fins; body cp ~1.35 L forward of CG at M=0.6 and ~2 L near M=1.0).

## How the data were digitised
- PDF page 33 rendered at 5x (3055 x 3735 px), binarised. Axis calibration from the printed grid lines (grid detected automatically: vertical lines every 0.05 in Mach, 87.4 px; horizontal lines every 0.1 in CL_alpha, 0.05 in CD0, 0.2 in x/L).
- Grid lines masked and the remaining curve pixels connected-component labelled; mean curve position of each component read in calibrated units; curves identified by line style (legend: Basic store = solid, transition fixed = two equal dashes, larger fins = long-short dash, store body = dash-dot-dot) and by continuity/consistency with the text. Values at the Mach numbers in data.csv were interpolated from the labelled components (curve parts hidden under grid lines were interpolated by eye on 4x overlays).
- Second pass: converted points were over-plotted on the page-33 image (circles) and checked against the curves in all three panels (agreement within the line width).
- Number of values digitised: basic store 15 Mach x 3 quantities (CL_alpha -> CNa, CD0, x/L), larger fins 15 x 2 (CL_alpha, x/L), body alone 8 (CD0) + 11 (x/L). Total 94 rows in data.csv.
- Digitising error (1 sigma): CL_alpha axis +-0.004 (+-0.02 per rad); CD0 +-0.002 (subsonic and M>=1.05); x/L +-0.004 (+-0.03 cal). In the steep transonic drag rise (M 0.98–1.04) the error is dominated by the horizontal position of the curve (+-0.003 in M, i.e. +-0.01–0.03 in CD0); the report gives actual test Mach within +-0.005 of nominal. The `uncertainty` column also folds in the report's stated balance accuracy.
- Reynolds numbers in the `reynolds` column are Re on the reference length L = 37.5 in (not per ft; divide by 3.125 ft for per-ft), read from Fig. 3 (8-ft TT solid curve for M<=1.03 for the basic store and body; 8-ft TPT curve for the larger-fin variant and for basic-store M>=1.05).

## Derived quantities (read this)
1. **CL_alpha scale.** The Fig. 12 ordinate for CL_alpha is printed 0 to 0.8 with no unit/scale. Comparing with the CL-alpha data of Fig. 6a/8a (CL ~ 0.042–0.045 per degree between -2 and +2 deg at M=0.6–0.8) it is evidently **10 x (per degree)**, i.e. axis 0.44 <-> 0.044 per deg = 2.52 per rad. This is an inference from the other figures [INFERENCE]; the CL axis scale was checked at M=0.6 (slope 0.0437/deg from the digitised circles of Fig. 6a).
2. **CNa in data.csv = CL_alpha + CD0** (per radian, reference area S = 0.134 ft^2). The report gives only lift (wind axes), not normal force; at small alpha dCN/dalpha = dCL/dalpha + CD (CN = CL cos a + CD sin a). The raw CL_alpha is quoted in each row's notes. For the larger-fin variant CD0 is not separately readable in Fig. 12, so the basic-store CD0 is assumed (adds at most ~0.01-0.02/rad of uncertainty).
3. **Xcp**: Fig. 12 plots centre of pressure x/L from dCm/dCL at low lift (the report's definition), x positive forward of the CG (station 15.75 in), L = 37.5 in. Converted to calibres from the nose with d = 4.948 in: Xcp_cal = (15.75 - 37.5 x/L)/4.948. Values are about the *low-lift* slope (alpha ~ -2 to +2 deg or low CL); the real lift curve and moment are strongly nonlinear near M=1.0 (report p.6-7), so Xcp is *not* a constant-over-alpha cp there.
4. **CD0/CA**: CD at zero lift, wind axes (identical to the axial-force coefficient at alpha=0).

## Base-drag, sting and correction caveats
- **Base pressure drag removed**: "the lift and drag coefficients ... have been adjusted to the conditions of free-stream static pressure at the base of the model" (report p.4). The base chord-force coefficient C_Db = (p_b - p_0) S_b / (q S) is plotted in Fig. 4. At alpha=0 (read by eye, +-0.002): body alone about 0.007 at M=0.6 rising to about 0.010 at M=1.03; finned stores (basic, larger fins) within about +0.002 to -0.003 over M 0.6–1.2 (basic store in 8-ft TT about +0.002 at M=0.6 falling to 0; pressure-tunnel points about -0.001 to -0.003). So the CD0 values in data.csv are 'base pressure at p_inf' forebody + fin + lug + friction drag; adding the base term gives the as-measured total. The base here is a small annulus (S_b/S = 0.043), around a sting.
- Sting support interference NOT corrected (report p.5). The fins pass within a few tenths of an inch of the sting.
- In the pressure tunnel runs a buoyancy correction (longitudinal Mach gradient) was applied to CD (Fig. 5) and a flow-angularity correction (about -0.15 deg, text OCR'd as '-001500', i.e. -0.15 deg) was applied to alpha; no buoyancy correction needed in the 8-ft TT [p.5].
- Slotted-wall tunnel; no wall/blockage correction beyond the above. Boundary-reflected disturbances limited the 8-ft TT data to M<=1.03 (report p.3-4); the M = 1.03–1.2 portions of the summary curves of Fig. 12 for the basic store and larger fins are **arbitrary fairing** ("no data were recorded between Mach numbers of 1.03 and 1.2", p.6) except at M=1.2 (pressure tunnel). In data.csv the 1.05, 1.1 and 1.15 values come from these faired curves (they interpolate the tunnel-tunnel gap) and are therefore less reliable than M<=1.03 and M=1.2.
- Report accuracy (p.5): CL +-0.02, CD +-0.010, Cm +-0.004 ("generally better than"), alpha +-0.15 deg, Mach within +-0.005 of nominal, local Mach deviations <= 0.010.
- Nonlinearity: CL(alpha) is nonlinear at low alpha near M=1 (mounting lugs and body), so the Fig. 12 slopes are 'averaged between -2 and +2 deg' (p.7), not alpha->0 limits.
- Original vs corrected nose fairing: the solid basic-store curves are from the original-nose tests (Figs 6/7), the larger-fin curves from the corrected-nose pressure tunnel tests (Fig. 9). The report finds little effect subsonically, but the low-alpha lift slopes from Fig. 8a (corrected nose, ~0.033/deg at M=0.8) are visibly lower than Fig. 6a (original nose, ~0.042/deg): the difference between configurations is therefore partly the nose fairing, not only fin area. Do not attribute the whole CL_alpha difference between 'basic' and 'larger fins' to the fins.
- Identification caveats: the line style of overlapping curves in Fig. 12 is hard to read; the basic-store (solid) curve is identified continuously from M=0.6 (CD0 = 0.059 at M=0.6 matches text 'approximately 0.060'; 0.29 at M=1.2 matches text). Body-alone CD0 is the lowest curve (also consistent with the text statement that the lug+fin drag increment at supersonic speed is 2–3 times the subsonic increment). Fixed-transition and phi=0 curves were not extracted. The curve starting at M=0.8 in the CL_alpha panel (0.35 -> 0.52, dashed) is most likely the fixed-transition (correct nose) variant [INFERENCE: it begins at M=0.8, the first pressure-tunnel Mach number, and its slope agrees with the Fig. 8a low-alpha slope] and was not used.
- Not included: CN/Cm vs alpha tables (Figs 6-9 are multi-Mach offset plots with symbols superposed; not digitised), Cmq, Clp (not measured: static tests).
- Quality: B (careful plot digitising of summary curves; the CD0 transonic rise and the Mach 1.03–1.2 fairing are rougher).
