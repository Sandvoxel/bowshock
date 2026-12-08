# NACA RM L53I01 (Stoney 1953): zero-lift drag of parabolic-arc-nose bodies with a flat base, fineness 8.91, 10.63, 12.13, M = 0.8-1.3 (free flight)

**Split:** training

## Registry notes

* Free-flight data (Langley helium gun, Wallops Island; Doppler-radar deceleration; power-off), NACA RM L53I01 (NTRS 19930087913). Fins: yes (3 fins, same on all models). `CD0` rows only (28 scored, 0 reference): total drag coefficient WITH the flat base (Rb/Rm = 1.0, base area = frontal area, no sting) on pi d^2/4 of the 1.5 in diameter, from the digitised faired curves of Fig. 3 (the flat-base curve is the highest subsonic curve of each panel). Mach range of the scored rows 0.80 to 1.20 (1.25 for fineness 10.63).
* Variants `fineness_8_91`, `fineness_10_63`, `fineness_12_13` (rows carry `vehicle=`): one report, one model series (nose and fins identical; the three cylinder lengths).
* The digitiser's 60 rows are PCHIP samples of the digitised curve every 0.025 Mach (not independent measurements); only the rows on the 0.05 Mach grid are staged in `data.csv` (the full set stays in `raw.csv`), so one faired record is not counted twice as often.
* `reynolds`: the digitiser gives Re on the body length (interpolated linearly in Mach between the report's end values, 6-8.5e6, 7.2-10.1e6, 8.2-11.6e6); converted to per metre by dividing by the body length (13.36, 15.96, 18.20 in).
* **Uncertainty:** the digitiser's `sqrt(0.008^2 + 0.003^2 + (dCD/dM x 0.005)^2)`: the report's stated +-0.008 in CD (all causes except temperature), digitising 0.003 and the report's +-0.005 in Mach through the local slope (0.0085 to 0.013 in the transonic rise). The report's separate temperature-profile error (+-0.005 CD, +-0.01 M, common to a firing group) is not added. The registry floor (0.005) is not binding.
* Nose: the printed parabolic arc (K = 1 series, tangent to the cylinder) mapped to Bowshock's tangent ogive of the same length (radius within 0.7 % of R of the printed ordinates; Bowshock's own `parabolic` shape is K = 0.5, a clearly different nose). The fin station follows the 87 % rule (shifts slightly between the three bodies).
* Geometry gaps: none significant; see `geometry.toml`. The report's afterbody series (boattails of base ratio 0.7, 0.438, 0; conical afterbodies) are not in `raw.csv`, only the flat-base bodies.
* Checked against the PDF text (`19930087913.txt`): fin areas, the 87 % station rule, the fineness ratios and the stated accuracy were compared with the digitiser's `geometry.md`; the Fig. 3 curve levels were not re-digitised.


## Split assignment

Report NTRS 19930087913; the free-flight nose-drag data of NASA TR R-100 (which the model's transonic nose-drag table is built from) are this series of helium-gun models: contaminated for a holdout, training (rule 2). Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source — NACA RM L53I01

## Citation
William E. Stoney, Jr. (Langley Aeronautical Laboratory, Langley Field, Va.), "Some Experimental Effects of Afterbody Shape on the Zero-Lift Drag of Bodies for Mach Numbers Between 0.8 and 1.3," NACA Research Memorandum RM L53I01, National Advisory Committee for Aeronautics, Washington, 1 October 1953 (text dated 12 Aug 1953; declassified 13 Sep 1957). 25 PDF pages.
(Assignment text gave "J. H. Stoney"; the report prints William E. Stoney, Jr.)
NTRS: https://ntrs.nasa.gov/citations/19930087913 (PDF: https://ntrs.nasa.gov/api/citations/19930087913/downloads/19930087913.pdf)

## What is in data.csv
- Quantity: CD0 (zero-lift total drag coefficient), total configuration with fins and flat base, power-off (gun-launched, coasting).
- Reference area: frontal area of the 1.5 in diameter body = 1.767 in^2 (Cd = Drag / (dynamic pressure x pi R_m^2), symbols p.2).
- Test type: free flight, Langley helium gun at Wallops Island, Doppler-radar velocity-time history differentiated to give deceleration, gravity removed with flight-path angle, standard atmosphere corrected to ground conditions (printed pp.3-4).
- Three configurations = parabolic-arc nose (l/d = 7.13) + cylindrical afterbody (Rb/Rm = 1.000) of l/d 1.78, 3.50, 5.00 -> total fineness 8.91, 10.63, 12.13; body length 13.36 / 15.96 / 18.20 in. Identified in `notes` by "body fineness".
- Rows: 60 (8.91: 19 rows M 0.80-1.24; 10.63: 22 rows M 0.80-1.30; 12.13: 19 rows M 0.80-1.25), alpha = 0. Rows are PCHIP samples of the digitised curve every 0.025 M plus end points; not independent measurements.

## Figures / pages used (PDF page = printed page + 1)
- Fig. 1 test configurations: printed p.14 = PDF p.15 (geometry).
- Fig. 3 total-configuration drag coefficients of parabolic afterbodies: printed p.16 = PDF p.17 (l/d = 1.78 top panel, l/d = 3.50 bottom panel) and printed p.17 = PDF p.18 (l/d = 5.00, "Figure 3.- Concluded"). The Rb/Rm = 1.000 curve is the highest-subsonic-drag curve in each panel (largest base drag); identified from the legend arrows and the ordering of subsonic levels (flat base ~0.25-0.28 vs 0.13-0.21 for the boattails).
- Text on tare/base/transition: printed pp.3-6 (PDF 4-7). Fig. 5 (drag breakdown at M = 1.2, shaded tare areas) and Figs. 6-10 are derived/estimated quantities and were not digitised; Figs. 3 (other Rb/Rm), 4 (conical vs parabolic) not digitised.
- No table of CD values is printed.

## How digitised
- PDF rendered with pypdfium2 at 5x; calibration from the printed grid lines (grid detected from dark-pixel column/row sums: e.g. top panel M = 0.8 + (x-143)/2930, CD = 0.05 + (1125.5 - y)/2944 in render pixels; horizontal lines at CD = 0.05 steps and vertical lines at M = 0.05 steps agree with the labelled axes to < 1 px).
- Curve traced by eye on 1.4-1.5x zoomed crops with a pixel grid (dashed curve with long dashes; 30, 28, 34 hand-picked points for the three bodies), PCHIP-interpolated to a 0.025 Mach grid and overlaid on the page to check (all overlay marks within ~4 px = ~0.001-0.002 in M and CD of the pen line).
- Estimated digitising error: +/-0.003 in CD, +/-0.002 in M; slightly worse (+/-0.005 CD) in the steep rise (M 0.95-1.03).
- `uncertainty` = sqrt(0.008^2 + 0.003^2 + (dCD/dM x 0.005)^2): the report's +/-0.008 in CD (all causes except temperature), digitising 0.003, and the report's ~+/-0.005 in M propagated through the local curve slope.

## Report's own stated accuracy
- Error from atmospheric temperature profile (speed of sound mean error ~ +/-10 ft/s): about +/-0.005 in CD and +/-0.01 in M, varying erratically with Mach and common to all models fired in the same group (the 1.78 flat-base body in firing group I, the 3.50 bodies in group III, the 5.00 flat-base in group V; group elapsed time < 2 h), so comparisons within a group are more accurate. Experience indicates Mach accuracy better, ~+/-0.005. In CD, "the order of the error due to all causes other than temperature variations is +/-0.008" (printed p.4). The temperature term is NOT added in the `uncertainty` column.

## Reynolds number
Report: Re (body length) between 6e6 and 8.5e6, 7.2e6 and 10.1e6, and 8.2e6 and 11.6e6 for the short, medium and long bodies over M = 0.8 to 1.3 (printed p.5; abstract says "about 10 x 10^6"). The `reynolds` column is my linear-in-Mach interpolation between those end values (e.g. short body: 6.0e6 at M 0.8 to 8.5e6 at M 1.3). Not measured per point. [INFERENCE: linear in M]. Sea-level check at M = 0.8, 13.36 in: Re ~ 6.1e6, consistent.

## Caveats
- Transition: report states that the bodies "appear to be in a critical range of Reynolds numbers" but that "the presence of the fins makes transition fairly certain"; flow at the base is assumed turbulent (p.6). No transition strip; surface finish not stated.
- Base drag included: flat full-diameter base (Rb/Rm = 1.000, base area = frontal area). The drag difference between measured total and sum of (Van Driest turbulent friction + nose pressure drag by characteristics + fin drag measured on a cylindrical rocket model) equals about the cylindrical-base pressure drag of ref. 7 ("tare" decomposition in Fig. 5, not digitised; quantitative values not printed).
- Fin drag is included in CD. For the report's own tare estimate it uses fin drag "measured on a cylindrical rocket model, reference 6" (as printed); fins have t/c = 0.0278 and exposed area = 5.505 x frontal area; see geometry.md.
- No sting or tail nut (free flight). Fins are metal; long models partly wood.
- Each curve is one faired flight record; long dashed curve style is the author's, not a data gap. Lines of different Rb/Rm cross in the transonic rise, so curve assignment relies on arrows and subsonic ordering (confident for the flat-base curves because they are the topmost at every Mach number).
- Fin position is fixed by the 87%-of-length rule, so the fin station relative to the base shifts slightly between the three bodies (see geometry.md); the fin-to-body interference therefore is not strictly identical across fineness ratios.
- Quality verdict: B (careful plot digitising of faired continuous curves).
