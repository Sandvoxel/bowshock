# NASA TR R-100 (Stoney 1961), configurations 74-77 and 106-109: zero-lift total drag of fin-stabilised parabolic bodies, free flight, M 0.8-2.1

**Split:** training

## Source

William E. Stoney Jr., "Collection of Zero-Lift Drag Data on Bodies of Revolution from Free-Flight Investigations", NASA Technical Report R-100 (1961; supersedes NACA TN 4201), Langley Research Center, Pilotless Aircraft Research Division.
NTRS: https://ntrs.nasa.gov/citations/19630004995 (id 19630004995); PDF https://ntrs.nasa.gov/api/citations/19630004995/downloads/19630004995.pdf (194 PDF pages; PDF page = printed appendix page + 4; the appendix figure of configuration n is on PDF page n + 17, rotated 90 degrees).

Configurations used (all "smooth" bodies of Table I, p. 4-5; rocket tests): 74, 75, 76, 77 (fineness l_T/d = 8.91) and 106, 107, 108, 109 (l_T/d = 12.50). They are the report's rocket-launched, fin-stabilised bodies with a parabolic nose and a parabolic afterbody (no cylindrical section), the five-times-scale models of the NACA RM L53I01 series (same three-fin hexagonal-section fin, same 0.19 base area ratio). One folder, eight variants `cfg74` ... `cfg109` (rows carry `vehicle=`).

## What is transcribed

* `CD0` rows: the faired total-drag curve `C_D,T` of the part (b) of each configuration's appendix figure (printed pages 87-90 for 74-77, 119-122 for 106-109), **digitised** (no table of the values exists in the report). Pages rendered at 6x (about 1000 px per Mach unit), deskewed (the scans of 106-109 are tilted by up to 1.5 degrees), calibrated on the printed 0.05 x 0.05 grid lines (Mach and C_D ticks) and read against a data-coordinate overlay (0.005 grid); curve centre read to about 0.003 in C_D and 0.002 in M.
* Quantity: total zero-lift drag coefficient of the whole fin-stabilised configuration **including the base drag** (the base is a flat annulus of 3.28 in diameter closing the boattail; the sustainer nozzle behind it is not described), on the body frontal area pi d^2/4 (d = 7.498 in; the report: "total zero-lift drag coefficients based on body frontal area"). alpha = 0 (zero lift by definition of the test: the fin-stabilised models fly at or near zero lift; the report gives no trim).
* Reynolds number: the N_Re line of part (b), based on body length (66.81 in or 93.72 in), read to about +-2e6 and converted to a Reynolds number per metre by dividing by the length. 74: 20e6 at M 0.8, 60e6 at 1.6; 75: 23e6 at 0.9, 61e6 at 1.6; 76: 13e6 at 0.855, 53e6 at 2.1; 77: 21e6 at 0.85, 60e6 at 1.67; 106: 30e6 at 0.82, 75e6 at 1.56; 107: 31e6 at 0.8, 80e6 at 1.58; 108: 29.5e6 at 0.95, 66e6 at 1.6; 109: 23e6 at 0.7, 78e6 at 1.6 (interpolated linearly in M, as drawn).
* Surface state: Table I classifies the eight as "smooth" configurations. This is the report's geometric class (a meridian that increases to a maximum and then decreases, without inflection points) as opposed to "bumpy" bodies (Table II); it says nothing about surface finish, and the report states none for these models (the average friction coefficients are for insulated flat plates; the report's `C_D,f` is calculated for fully turbulent body and fin flow, shown by the square symbols of part (b)). No roughness is entered.
* Test method (report pp. 1-3): rocket-launched, models tracked by CW Doppler radar (velocimeter accurate to 0.2 %), deceleration obtained by differentiation, atmosphere from a radiosonde flight; power-off coasting. The wavy supersonic curves of 76, 108 (and the bump of 107 model b near M 1.5) are attributed by the report to afterburning of the sustainer rockets.

## Uncertainty

Each row: `sqrt(0.010^2 + 0.004^2 + (slope x 0.01)^2 + extra^2)`. 0.010 = the report's own accuracy statement "Delta C_D = +-0.01" (p. 2: the all-causes limit derived from the comparison of identical models 8, 22, 27-30, 75-77, 106-109, 128, 139, 151); 0.004 = digitisation; slope term = the report's "Delta M = +-0.01" through the local slope of the faired curve (central difference over +-0.02 in M); `extra` = half the C_D difference between the two models (a, b) where both curves are drawn and the row is their mean, plus 0.004-0.008 for the model-to-model scatter of 76 (0.003-0.011 for 107, 108). `u_stated=0.010` is in every row. Rows on the steep transonic rise therefore carry 0.03-0.05 and the supersonic plateau 0.011.

## Which curve is registered

* 74, 106, 107, 108 (to M 1.2), 109 (to M 1.2), 75: one faired curve or the mean of the two near-coincident curves (75: solid line only, the dashed model b is within 0.005 in C_D; 106 and 107, 108: mean of models a and b, half their difference in the uncertainty).
* 76 (three models a, b, c): the solid curve `model_a`, the only one covering M 0.855-2.1, is the scored row set. Model c (dashed, 0.01-0.025 lower from M 1.05 to 1.5) and the wavy model b (low Mach number models, sustainer afterburning according to the figure caption) are **not** scored: six model-c rows are `use=reference`.
* 77 (models a, b): both curves registered as separate rows (`model_a` below M 1.25 is the only curve; `model_b` a second flight from M 1.30, up to 0.015 lower at M 1.4-1.6); both scored.
* 109 (models a, b): a single curve to M 1.2; from M 1.25 the two curves split (b falls to 0.174 against 0.199 for a at M 1.55): both registered as `model_a` / `model_b` rows, both scored; the 0.025 difference between identical models is of the order of the report's own limit of 2 x 0.01.
* 108: both models afterburn-wavy from M 1.25 (report caption): scored only to M 1.20; six rows at M 1.3, 1.4, 1.5 (`model_a`, `model_b`) are `use=reference`.

## Row counts

192 scored rows (74: 21, 75: 20, 76: 32, 77: 28, 106: 26, 107: 22, 108: 15, 109: 28) and 12 `use=reference` rows (76 model c: 6; 108 afterburn region: 6).

## Geometry (see `geometry.toml` for the numbers)

Sources: Table I (l_T/d, l_N/d, l_A/d, base area ratio A_b/A_max = 0.19, S_F/A_max = 11.0) and the sketch of each configuration (dimensions in inches): total length 66.81 (74-77) and 93.72 in (106-109), base diameter 3.28 in, fin chord 9, thickness 0.25, 45 degree leading edge, three fins at 120 degrees (end view), fin station dimension lines (51.48, 53.45, 51.81, 51.48, 75.84, 74.98, 75.84, 76.45 in to the root leading edge). Printed body equations (p. 3): nose r/R = 2 x/l_N - (x/l_N)^2, afterbody r/R = 1 - (1 - r_b/R)(x/l_A)^2.

Judgement calls:
* **Nose**: the K = 1 parabolic arc is mapped to Bowshock's tangent ogive of the same length (Bowshock's `parabolic` is K = 0.5); same mapping as `stoney-l53i01-fineness`. Largest radius deviation about 1.5 % of R (l_N/d = 1.78 of configuration 74).
* **Afterbody**: ten conical frusta with ends on the printed parabola (the geometry has no parabolic-arc segment).
* **Fins**: exposed span derived from the printed tip radius of 76 (11.61 in) and 107-109 (11.84 in) minus the body radius at the root leading edge (8.1-9.3 in); for 74, 75, 77 and 106 no radial dimension is printed and the sibling value is used. The sketches of those four are drawn with a fin whose tip radius scales to 10.2-10.5 in (a fin about 10 % smaller than the dimensioned section drawing); S_F/A_max = 11.0 (printed for all eight) implies a span of about 9 in, which supports the larger value. Tip chord = root chord (parallelogram plan, trailing edge parallel to the 45 degree leading edge; the tip trailing edge overhangs the base plane as drawn). Section: hexagonal, 3 + 3 + 3 in of the 9 in chord, 0.25 in thick (the section detail of every sketch).
* **Fin station**: the dimension lines 60.48 (74, 77) and 84.84 (106, 108) end on the root trailing edge in the drawings (leading edge = dimension - 9); 53.45 (75), 51.81 (76), 74.98 (107) and 76.45 (109) end on the root leading edge. This reading is consistent with the 87 %-of-length station rule used for the L53I01 models.
* **Not represented**: the nozzle cavity and any sustainer rocket hardware behind the base; the base is the flat rim of the printed 3.28 in base diameter.

## Reference-only rows

`use=reference`: 76 model c (6 rows, a second flight of the same model 0.01-0.025 below the registered curve; the figure caption attributes the waviness of the low-Mach models to afterburning, so the low curve is not selected arbitrarily) and 108 supersonic (M 1.3-1.5, 6 rows; the figure caption says both models were afterburning, causing the wavy curve of C_D).

## Not registered

Nothing of the eight requested configurations was left out. The report's wind-tunnel comparison for configuration 109 (Fig. 1, drag-rise increment only) is not a total-drag table and is not used.

## Split assignment

Assigned by the rule in docs/validation.md ("The split"), from the report number, the quantity and the Mach range alone, before the model was evaluated on this configuration: step 1, the model was built from this report (the Stoney nose-drag table): training, outside the alternation.
