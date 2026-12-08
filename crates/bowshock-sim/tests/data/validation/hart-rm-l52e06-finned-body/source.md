# NACA RM L52E06: Hart, free-flight drag of an ogive-cylinder with stabilising fins, tail nut and nose sting, M 0.68-1.41

**Split:** training

## Registry notes

* **Source.** Hart, NACA RM L52E06 (NTRS 19930087048): rocket-boosted free-flight models of 5.00 in diameter and fineness 11 launched at Wallops Island, coasting (power-off) drag from the deceleration measured by Doppler radar and a radar theodolite, atmosphere from radiosondes. kind=free_flight; no angle of attack was measured (trim below 1 degree calculated; `alpha_deg = 0` is a label). Coefficients on the body frontal area 19.635 in^2 = pi d^2/4. Configurations: A finless, D finless + tail nut, F finless + tail nut + nose sting, E four fins + tail nut, G four fins + tail nut + nose sting (B, C: base-pressure runs only).
* **Variants** (`vehicle=`): `finless` (A, D; F is reference), `finned` (E; G is reference). The row notes give the configuration letter.
* **`CD0`** (zero-lift drag WITH the base): Fig 9 individual flight points of A, D and F (21, 25 and 21 points) and the Fig 10 faired curves of E and G (41 points each at 0.02 Mach steps, 0.01 from M 0.92 to 1.08). The Fig 10 curves are faired by the author, so neighbouring E and G rows are not independent measurements. 149 rows: 21 + 25 (A, D, scored), 41 (E, scored), 21 + 41 (F, G: `use=reference`).
* **`CA_nobase`**: Fig 12 fore drag `CD - CD_B` of config A (37 faired points, M 0.68 to 1.24), i.e. the measured total drag minus the base-drag coefficient computed from the measured rim and centre base pressures (CD_B = 0.64 rim + 0.36 centre, which reproduces the Fig 8 values), so the drag with the base force removed. It uses the same flights as the Fig 9 A points; the two sets are not independent (the CA_nobase rows test the forebody, the CD0 rows the base on top of it). Subsonic fore drag of 0.072 to 0.080 shows laminar flow over part of the body (the report says so), so the fully turbulent model is expected to over-predict it there.
* **Not scored / left in raw.csv:** the base pressure coefficients Cpb (rim and centre, A, B, C) and the base drag CD_B (A, C): not registry quantities.
* **Reynolds.** `reynolds` = the middle of the Fig 5 Mach-Reynolds band (given per row in the digitiser's notes) on the body length 55.06 in = 1.3985 m, per metre. The individual flights are not identified; the band spans about +-15 percent.
* **Uncertainty.** `CD0`: 4 percent of the drag (the report's probable error, p.4, a 50 percent confidence bound, so a 1-sigma is probably larger: lower bound) from the digitiser, with the 0.005 floor where it is lower; `CA_nobase`: 4 percent of the total drag (fore + base, the base from the Fig 8 A curve interpolated at the row's Mach number) because the fore drag is the difference of two measured quantities (the digitiser left the Fig 12 uncertainty blank). The Mach-number error (+-0.01, upper limit 20 ft/s in airspeed) is not in the uncertainty (the force break shifts with it).
* **Geometry gaps** (see geometry.toml): nose from ordinates mapped to the tangent ogive (rms 0.068 in); the hollow base (rim of 1 in and a 3 in diameter centre exposed to the body interior: Bowshock's base is a flat disc and its base drag uses a single base pressure); the tail nut and nose sting (F, G are reference; the nut's effect is within the scatter and ignored for D and E); fin section (flat plate 0.091 in thick, rounded LE and square TE: `square` as a tie).
* **Judgement calls.** F and G (nose sting) are reference rather than scored: the sting raises the subsonic drag by about 0.024 on the fin-stabilised body, which the model cannot represent. D and E are scored although they have the tail nut (the report finds D against A and E against C within the scatter); if that is wrong the effect is 0.005 to 0.01 in CD. The identity of the E (solid) and G (dashed) curves in Fig 10 follows the arrow tips and the statement that the sting raises the subsonic drag (checked on the page image: E 0.335 at M 0.7, G 0.36; peak of E 0.505 near M 1.05).


## Split assignment

Report NTRS 19930087048; category A, 4th: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: Hart, NACA RM L52E06 (1952)

## Citation
Roger G. Hart (NACA Langley Aeronautical Laboratory, Langley Field, Va.), "Effects of Stabilizing Fins and a Rear-Support Sting on the Base Pressures of a Body of Revolution in Free Flight at Mach Numbers from 0.7 to 1.3", NACA Research Memorandum RM L52E06, National Advisory Committee for Aeronautics, Washington, 22 September 1952 (declassified 25 May 1956). 8 text pages + 1 table + 12 figures (PDF = 20 pages incl. cover). The author is **Roger G. Hart** (the assignment text said "C. E. Hart"; the report prints Roger G. Hart). The title says "Base Pressures" (plural).
URL: https://ntrs.nasa.gov/citations/19930087048 (PDF: https://ntrs.nasa.gov/api/citations/19930087048/downloads/19930087048.pdf)

## What was measured
Free-flight, rocket-boosted (HVAR booster, separated; config G also a 3.25-in Mk 7 internal sustainer) models launched at Wallops Island, **coasting (power-off) drag from deceleration**, tracked by Doppler radar velocimeter + SCR-584 radar theodolite, atmosphere from radiosonde balloons (air assumed at rest relative to ground). Drag = deceleration minus gravity component. Models: 5.00-in-diameter fineness-11 ogive-cylinder in configurations A-G (see geometry.md). Total drag coefficient is **based on body frontal area S = 19.635 in^2** and **includes base drag**; base is the annular rim + 3-in hollow centre described in geometry.md. Zero-lift (alpha = 0 assumed): calculations indicate trim alpha < 1 deg for the finless body; no alpha measurement was made. Test Mach range 0.7-1.3 (curves to 1.34), Reynolds number on body length (55.06 in) 15e6-45e6 (Fig. 5).

## Figures/tables used (PDF page / report page)
| item | PDF p. | report p. | used for | rows in data.csv |
|---|---|---|---|---|
| Table I nose coordinates | 10 | 9 | geometry | - |
| Fig. 1 (a-f) configurations | 11-13 | 10-12 | geometry | - |
| Fig. 5 Mach-Reynolds band | 16 | 15 | Reynolds column | - |
| Fig. 6 rim Cpb, A vs B (sting) | 16 | 15 | Cpb | 40 (A) + 23 (B) |
| Fig. 7 rim & centre Cpb, A and C | 17 | 16 | Cpb | 38 (A centre) + 37 (C rim+centre) |
| Fig. 8 base drag CD_B, A and C | 17 | 16 | CD_base | 45 (A) + 23 (C) |
| Fig. 9 total CD, finless A, D, F (individual flight points) | 18 | 17 | CD0 | 21 (A) + 25 (D) + 21 (F) |
| Fig. 10 total CD, finned E and G (faired curves) | 19 | 18 | CD0 | 41 (E) + 41 (G) |
| Fig. 11 fin drag increments | 19 | 18 | not digitised (derived increments D->E, F->G, based on exposed fin area; not an allowed quantity) | 0 |
| Fig. 12 fore drag CD - CD_B, A | 20 | 19 | CD_fore | 37 |
Total 392 rows (149 CD0). Extra quantities beyond the standard list: `Cpb` (rim or centre in notes, negative values), `CD_base`, `CD_fore` (= CD - CD_B, measured, config A).

## Digitising method
Each page rendered with pypdfium2 at 4x (about 288 dpi); linear axis calibration by regression on the detected printed grid lines (grid lines every 0.05 M; every 0.05 CD in Figs 9-10, 0.04 in Figs 6-8, 0.05 in Fig 12; residuals <= 1.7 px at 4x, <= 0.0006 in data units on Fig. 9). Fig. 12 scan is skewed by 0.74 deg and was de-skewed before calibration; grid lines were masked.
* Fig. 9: symbols (circle = A, square = D, diamond = F) located by eye on 3x zooms, refined to the small central dot where visible (<= 3 px snap), converted, overlaid on the page and checked. 67 points, none omitted; the three overlapping symbols at M approx 0.68 (A, D, F) were separated by eye from a 10x zoom (larger uncertainty).
* Figs 10, 6, 7, 8, 12: curve pixels extracted by column (and, in steep parts of Fig. 10, row) scans after masking grid lines; curve identity (solid vs dashed, A vs C, rim vs centre) assigned from the legends/arrows and curve continuity; points interpolated with a monotone (PCHIP) fit onto 0.02 M spacing (0.01 for M = 0.92-1.08 on Fig. 10). Overlays of extracted points on the original page were inspected for Figs 6, 7, 8, 10.
* Identity assumptions: Fig. 10 solid = E (no sting), dashed = G (nose sting) (arrow tips, and text says the nose sting raises drag at subsonic speed; G is higher subsonically). Fig. 7 legend: long-dash = A rim, solid = A centre, medium-dash = C rim, short-dash = C centre (physically consistent: rim suction > centre suction; Fig. 8 CD_B reproduces the area-weighted sum). The A rim curve of Fig. 7 is the same as Fig. 6 and was digitised only from Fig. 6.

## Estimated digitising error
* Fig. 9 points: about +/-0.002 in M and +/-0.002 in CD (isolated symbols ~ +/-0.001); overlapped points (M approx 0.68, 0.90, 1.2) +/-0.004.
* Fig. 10 curves: +/-0.001 CD where a single curve is clean; +/-0.003 where G and E overlap (M approx 1.18-1.27, where single clusters were assigned to E) and +/-0.004 CD (~0.002 M) in the steep part M = 0.93-1.02 where the dashed G curve has gaps. Curves are faired curves (the report does not give the underlying individual flight points for E and G). Peak values: E 0.5055 at M approx 1.05; G 0.5145 at M approx 1.04.
* Figs 6-8, 12: +/-0.002 in the coefficient, +/-0.002 in M; A/C rim-vs-centre identity ambiguous within +/-0.004 in the transonic range 1.0-1.1 where curves cross (Fig. 7) — points that could not be identified were omitted (e.g. C centre M 1.00-1.02 and 1.05-1.11).

## Stated accuracy of the report
* CD: "the probable error in drag coefficient has been estimated to be less than 4 percent" (p.4, from scatter among faired curves of several previous config-E models); the data.csv `uncertainty` for CD0 is 0.04*CD, i.e. the report's probable-error bound (a probable error is a 50 %-confidence error, so a true 1-sigma can be about 1.5x larger; treat the column as a lower-bound 1-sigma).
* Mach number: probable error about +/-0.01 (airspeed error up to +/-20 ft/s upper limit; true value probably about half). Mach-number scatter also appears as shifts of the force-break Mach (the report attributes the apparent lower force-break Mach of config F in Fig. 9 to Mach error).
* Base pressure: instruments/atmospheric pressure accurate to about +/-0.07 psi, giving maximum errors in Cpb of +/-0.030 at M = 0.8 and +/-0.013 at M = 1.25 (p.5); the `uncertainty` of the Cpb rows is that maximum error, linearly interpolated in M (a bound, not 1-sigma). CD_base and CD_fore rows have blank uncertainty.

## Caveats
* Zero-lift assumed (alpha_deg = 0 is a label; no alpha measured; theoretical trim < 1 deg).
* **Base is not a solid flat disc**: rim annulus (1 in wide) plus 3-in-diameter hollow centre; centre-base pressure was measured inside the hollow body (cavity depth unknown). Base drag is included in all CD0 values; the coefficient basis S is the full 5-in frontal area.
* Reynolds column: Reynolds number on body length 55.06 in; value is the *midpoint of the Fig. 5 band* (lower 15.4e6 + 34.6e6*(M-0.66), upper 20.4e6 + 38.65e6*(M-0.66)), band limits given in each note; individual flights are not identified (Reynolds does not vary independently of Mach in this test).
* Boundary layer: not tripped; surfaces polished/lacquered. The report notes the low subsonic fore drag (CD - CD_B approx 0.072-0.080, Fig. 12) "indicates that laminar flow existed over a significant part of the body" — so the data are partly laminar subsonically. Transition is not located.
* Config E/C data were originally published in refs. 3 (Welsh, NACA RM L50F01) and 4 (Peck, NACA RM L50I28a); this report re-plots them. Config G, A, D, F are first published here. Config E/G curves are faired: no individual points are available.
* Nose sting (F, G) raises subsonic CD by about 0.024 (G - E at M = 0.7-0.85, Fig. 10) and roughly 0.005-0.01 (F - D, Fig. 9, scatter-limited); the report's estimate (viscous drag 0.0023 on sting wetted area) gives 0.009 and calls the effect "within the test accuracy". Tail nut (D vs A in Fig. 9, E vs C) effect is within scatter.
* Fig. 9 A, D, F are separate flights with Mach scatter; points at the same M differ by up to about 0.01 CD (scatter, consistent with the +/-4 % claim). A: finless body without nut. D: with nut. Differences A-D are not significant.
* The fins are blunt-trailing-edge rectangular-section plates; total CD of E at M = 0.7 is 0.334 (CD ~ 0.225 finless + about 0.105 fins incl. interference).
* Fig. 11 (fin-only drag, based on exposed fin plan-form area) was not digitised.
* Config B Cpb (Fig. 6) is the rim pressure with the 3-in rear-support sting (booster thrust tube) before booster separation.
