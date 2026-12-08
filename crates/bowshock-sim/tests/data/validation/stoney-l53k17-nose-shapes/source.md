# NACA RM L53K17 (Stoney 1954): transonic zero-lift drag of eight fineness-3 body noses on one fin-stabilised body, M = 0.76-1.26 (free flight)

**Split:** training

## Registry notes

* Free-flight data (Langley helium gun, Wallops Island; Doppler-radar deceleration; power-off), NACA RM L53K17 (NTRS 19930087953). Fins: yes (3 fins). `CD0` rows only: 70 scored, 0 reference. Quantity: the total drag coefficient of the whole body (12 cal, conical boattail to 0.438 d, flat base INCLUDED, fins, no sting) on pi d^2/4 of d = 1.5 in, from the faired curves of Fig. 3(a)-(c). The registry is a nose-comparison: the same body with eight noses. Mach range of the scored rows 0.80-1.20 (per nose: cone 0.80-1.25 (10); x^3/4 0.80-1.20 (9); x^1/2 0.85-1.20 (8); 1/2P 0.80-1.20 (9); 3/4P 0.80-1.20 (9); parabola 0.80-1.20 (9); L-V Haack 0.85-1.20 (8); Von Karman 0.85-1.20 (8)).
* Variants (rows carry `vehicle=`, `nose=` and `nose_match=`): `cone`, `pow_3_4` (r = x^3/4), `pow_1_2` (r = x^1/2), `parab_k1` (parabola K=1), `parab_k075` (3/4P), `parab_k05` (1/2P), `haack_lv` (L-V Haack), `von_karman`.
* **Nose mapping (judgement call):** Bowshock has five nose shapes, the report eight meridians; each is mapped to the nearest and the quality is tagged `nose_match=exact|good|approx`: cone, 1/2P (K=0.5) and Von Karman are exact; K=1 parabola -> tangent ogive (within 0.01 R at all ordinates of the fineness-3 nose); 3/4P and x^3/4 -> `parabolic` (K=0.5), x^1/2 and L-V Haack -> `von_karman` (approximate, ordinate differences up to 0.09 R; see the table in `geometry.toml`). The `approx` rows are scored; the owner may re-tag them `use=reference` if the shape mismatch should be excluded.
* The digitiser's 157 rows are PCHIP samples of each faired curve every 0.025 Mach plus end points (not independent measurements); only the rows on the 0.05 Mach grid are staged in `data.csv` (the full set stays in `raw.csv`).
* `reynolds`: the digitiser's Re on the body length (18 in; linear in Mach between the report's range 8e6 at M 0.8 and 15e6 at M 1.25, not measured per point) converted to per metre by dividing by 0.4572 m.
* **Uncertainty:** the digitiser's `sqrt(0.008^2 + 0.003^2 + (dCD/dM x 0.005)^2)`: the report's "of the order of +-0.008" in CD (treated as 1 sigma), digitising 0.003, and +-0.005 in Mach through the local slope (up to 0.011 in the transonic rise). The nose-to-nose differences are better than the absolute error (same programme), which the registry does not model. The 0.005 floor is not binding.
* Geometry gaps: the nose mapping above; the 1.63 deg boattail angle printed in the report text is inconsistent with the dimensions (3.22 deg used); the fin planform (span, sweep) is taken from the identical-looking fin of RM L53I01 since the report prints only the section and chord (scaled sweep ~42 deg, 1.8-1.9 in span); fin station scaled (+-0.2 in).
* Checked against the PDF text (`19930087953.txt`): the nose-factor table and printed accuracy were compared with the digitiser's `geometry.md`; Fig. 3 levels were not re-digitised.


## Split assignment

Report NTRS 19930087953; as stoney-l53i01-fineness: the same series of gun-launched models as the data of the nose-drag table, training (rule 2). Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source — NACA RM L53K17

## Citation
William E. Stoney, Jr. (Langley Aeronautical Laboratory, Langley Field, Va.), "Transonic Drag Measurements of Eight Body-Nose Shapes," NACA Research Memorandum RM L53K17, National Advisory Committee for Aeronautics, Washington, 5 February 1954 (work dated 3 Nov 1953; declassified 14 Oct 1957). 16 PDF pages.
(Assignment text gave the author as "J. H. Stoney"; the report itself prints William E. Stoney, Jr.)
NTRS: https://ntrs.nasa.gov/citations/19930087953 (PDF: https://ntrs.nasa.gov/api/citations/19930087953/downloads/19930087953.pdf)
Related: Perkins & Jorgensen, NACA RM A52H28 (ref. 1, M = 1.24-3.67, same noses; not digitised here).

## What is in data.csv
- Quantity: CD0 (zero-lift total drag coefficient), total configuration incl. base and fins, power-off (gun-launched, coasting).
- Reference area: maximum frontal area = pi (1.5 in)^2 / 4 = 1.767 in^2 (Cd = Drag/(q x max frontal area), report p.2).
- Test type: free flight, Langley helium gun, Wallops Island; velocity by Doppler radar, drag from deceleration (reduction as in ref. 4 = RM L53I01).
- Eight curves, tagged in `notes` as `nose=`: cone, x^3/4, x^1/2 (Fig. 3(a)); parabola, 3/4P, 1/2P (Fig. 3(b)); L-V Haack, Von Karman (Fig. 3(c)).
- Rows: 157 (cone 22, x^3/4 20, x^1/2 19, 1/2P 20, 3/4P 19, parabola 19, L-V Haack 19, Von Karman 19), alpha = 0.
- Mach ranges: cone 0.76-1.26, x^3/4 0.78-1.23, x^1/2 0.81-1.23, 1/2P 0.78-1.24, 3/4P 0.78-1.20, parabola 0.78-1.21, L-V Haack 0.81-1.23, Von Karman 0.81-1.23 (each curve spans the faired flight record drawn).
- Rows are PCHIP-interpolated samples of the digitised curve every 0.025 Mach plus the two curve end points (so ~0.025 spacing, not independent measurements).

## Figures / pages used (PDF page = printed page + 2)
- Fig. 1(a),(b) test configurations: printed p.10 = PDF p.12 (geometry).
- Fig. 3(a) power series, 3(b) parabolic series: printed p.12 = PDF p.14 (digitised).
- Fig. 3(c) Haack series: printed p.13 = PDF p.15 (digitised).
- Text on accuracy, Re range, flow state: printed pp.2, 4, 5 (PDF 4, 6, 7). Fig. 4 (tare drag, derived) and Fig. 5 (nose pressure drag, derived) were NOT digitised (not direct measurements).
- No table of CD is printed; only the nose factor table (printed p.7), recorded in geometry.md.

## How digitised
- PDF rendered with pypdfium2 at 5x (~360 dpi). Calibration from the printed graph-paper grid lines (heavy lines at each 0.1 M and 0.1 CD detected automatically by dark-pixel sums, e.g. Fig 3(a): M = 0.7 + (x-186)/2740, CD = (1198.5 - y)/2727 in render pixels).
- Each curve traced by eye on 1.5-3x zoomed crops with a pixel grid (dashed and solid curves; arrows and labels used to identify curves), supplemented by column-wise dark-run tracing where curves are close (Fig. 3(b) M > 1.1, Fig. 3(c) steep region). Hand-picked points per curve: cone 45, x^3/4 34, x^1/2 32, parabola 45, 1/2P 49, 3/4P 41, Von Karman 39, L-V Haack 40; interpolated with PCHIP (monotone) to the 0.025 M grid.
- All points overlaid on the rendered page and checked visually; misfit seen in overlays <= ~5 render pixels (<= 0.002 M, 0.002 CD).
- Estimated digitising error: +/-0.003 in CD and +/-0.002 in M for isolated curve segments; up to ~+/-0.006 in CD equivalent in the steep drag-rise (M 0.95-1.05, where three curves overlap and dashes have gaps) and where two curves merge (Fig 3(b) M 1.15-1.22, Parabola/1/2P; Fig 3(c), L-V Haack and Von Karman are indistinguishable (< 0.003) between M ~0.97 and ~1.07).
- `uncertainty` column = sqrt(0.008^2 + 0.003^2 + (dCD/dM x 0.005)^2), i.e. the report's stated +/-0.008 in CD (treated as ~1-sigma — the report says "of the order of"), digitising 0.003, and the report's +/-0.005 in M propagated through the local slope of the curve (the slope term raises uncertainty to ~0.011 in the transonic rise).

## Report's own stated accuracy
"The accuracy of the data as estimated from experience with previous models is of the order of +/-0.008 in total CD and +/-0.005 in M" (printed p.4). Nose-to-nose differences within the same Mach range are better than the absolute error (all eight were tested in the same program).

## Reynolds number
Report gives only the range: 8 x 10^6 to 15 x 10^6 based on body length (18 in), over M = 0.8 to 1.25 (printed pp.1-2). The `reynolds` column is my linear interpolation of that range in Mach (8e6 at M = 0.8, 15e6 at M = 1.25; extrapolated to 7.4e6 at M = 0.76 for curves that start below 0.8). It is NOT a per-point measurement. [INFERENCE: linear in M]. (Sea-level check: M = 0.8, 18 in -> Re ~ 8.2e6, consistent.)

## Caveats
- Boundary layer: report assumes fully turbulent flow throughout the test range, based on (total drag - Van Driest turbulent friction) ~ 0.025 at M ~ 0.8, consistent with a cylinder-afterbody base pressure (Cp_base ~ -0.13 vs -0.125, ref 6). The cone-nose body has higher subsonic drag, attributed to the 9.48 deg nose-cylinder corner. Surface finish not stated (wood bodies, aluminium fins).
- Base drag included (flat 0.657 in diameter base = 0.19 x frontal area on a 5-cal boattail, base not a sting). No sting or tail nut (free flight). Fin drag included.
- Tare (afterbody + fin + base pressure drag) derived by the author (Fig. 4: subsonic level assumed 0.025, M = 1.2 value from cone theory) is not measured data and is not in data.csv. The report states the isolated fin pressure drag is of the order of 7 percent of the total supersonic drag (p.5).
- Mach scatter: each curve is a single faired flight record (one model per configuration, drag from Doppler-derived deceleration), not scatter of many points; dashed segments in the figures are the author's line style, not interpolation gaps.
- Figure 3 shows the "friction drag" (calculated Van Driest, fully turbulent) as well; it is calculation, not measurement, and is not digitised.
- Fig 3(a) cone curve ends at M ~ 1.26, other curves between 1.20 and 1.24.
- Quality verdict: B (careful plot digitising of faired continuous curves; no symbols).
