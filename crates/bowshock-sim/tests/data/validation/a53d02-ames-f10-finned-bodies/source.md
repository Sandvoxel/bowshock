# NACA RM A53D02 (James & Carros 1953): fin-stabilised fineness-10 ogive-cylinder, free flight, zero-lift drag M 0.6-10

**Split:** training

## Split assignment

Assigned by the rule in docs/validation.md ("The split"), from the report number, the quantity and the Mach range alone, before the model was evaluated on this configuration: stratum drag/transonic-inclusive (units: Hart-body pair L50E19a+L50F01, A53D02, L55H09 in report-id order), 2nd: training.

## Citation

James, Carlton S., and Carros, Robert J.: *Experimental Investigation of the Zero-Lift Drag of a Fin-Stabilized Body of Fineness Ratio 10 at Mach Numbers Between 0.6 and 10.* NACA Research Memorandum A53D02, Ames Aeronautical Laboratory, Moffett Field, Calif., 1953 (declassified).
NTRS: https://ntrs.nasa.gov/citations/19930087740 (PDF https://ntrs.nasa.gov/api/citations/19930087740/downloads/19930087740.pdf, 40 PDF pages; PDF page = report page + 2; also https://www.rasaero.com/dloads/NACA%20RM%20A53D02.pdf, printed report only). NTRS id string: 19930087740.

## Measurement

Free flight in the Ames supersonic free-flight wind tunnel (model gun-launched, spark shadowgraphs at four stations of an Invar scale, chronograph; deceleration from the four time-distance points; drag = m a). M < about 4: fired through still air ("air-off"); M > 4: fired upstream into the tunnel air stream ("air-on"). Reynolds number (free-stream, on the 2.50 in model length) 0.9e6 to 16e6 (Fig 4). Reference area: the body base area, D = 0.250 in (symbol list: `CD = drag/(A_B q)`), base drag included: registry quantity `CD0` only. The zero-lift drag is the total drag measured with the small pitching motion of the model, reduced by an estimated drag-due-to-angle-of-attack increment (report eq. 1-2, ΔCD = CN·α̅-type, accurate to +/-25 % of the increment). No wall-interference correction was applied (report p. 11, footnote: believed small). All values are `alpha_deg = 0`.

## What was registered (46 rows, 45 scored, 1 `use=reference`)

| vehicle | rows | source | how |
|---|---|---|---|
| `basic` | 31 | Fig 11 (PDF p. 33): one symbol per round | digitised; Mach and Reynolds number from the printed Table I (PDF p. 20-21) |
| `bevel` | 5 | Fig 17 (PDF p. 38): squares, fin LE = symmetric 40 deg bevel | digitised |
| `blunt` | 10 | Fig 17: circles, blunt fin LE (9 scored, 1 `use=reference`) | digitised |

* **`basic` (Fig 11 symbols).** The figure plots the 31 rounds of Table I as circles with a centre dot: all 31 were read (a circle-Hough fit separated the overlapping circles at M 4.57-4.72, 5.33-5.49 and 7.18-7.29; M 10). The Mach number of each row is the **Table I value** (the plotted Mach is the one adjusted by dCD/dM (Maverage - M), Table I footnote 4); the table does not tabulate CD, so the CD of each round is the digitised ordinate. Mapping of symbols to table rows is by order in Mach, which is unambiguous except where stated in the notes column of the row: M 1.57/1.58 (two symbols at the same abscissa, CD 0.446 and 0.458: the pairing is arbitrary), the two M 4.57 rounds (assigned to R = 7.5e6 and 6.9e6 by the CD0 of Fig 16, 0.205 and 0.19), M 7.18/7.19/7.21 (four symbols at M 7.2, three of them within 1.5 px of each other; pairing of the three lower-Reynolds-number ones with the table partly arbitrary; the report also notes that M = 7.2 data look high and that models deformed at launch, so those four rows carry an extra 0.012 in `uncertainty`) and the two M 10 rounds (R = 15.9e6/16.0e6, ΔCD/CD0 = 0.41/0.85: pairing arbitrary, the pair differs by 0.009).
* **`bevel` / `blunt` (Fig 17).** "Preliminary" data from rounds fired during launching development (report p. 15; no table): symmetric 40 deg bevel (Fig 1b) and blunt (Fig 1c; the leading edge is "composed of elements of the surface of revolution formed by rotating the fin plan form about the body axis", i.e. flat faced). Per the report the bevel has almost no effect on the total drag and the blunt edge adds about 0.02 in CD0 below M 5 (4-10 %). Read from the plot symbols: Mach from the abscissa (+/-0.03), CD0 (+/-0.003). The legend symbols (square and circle at the upper right of the plot, and the large circle next to "Blunt") were not read. The circle at M 0.97 is `use=reference` (steep transonic rise: the Mach read error is worth more than the stated CD0 uncertainty). Whether the circles/squares carry the same alpha correction as Fig 11 is not stated.
* **Not registered:** Fig 16's M 4.7 / 7.2 Reynolds-number dependence (same rounds as Fig 11; used only to pair symbols); Fig 6 (drag at angle of attack, not zero-lift); Fig 12 (the report's theory curve is not data; its "experiment" symbols are the Fig 11 means); Fig 13 (NOL results, wind tunnel of a nearly identical model, ref. 20-21: reports not fetched, only a faired curve is shown in this report). No fin-off body, no fin-thickness variation exists in the report; the only fin variation is the leading-edge profile (bevel, blunt).
* **Transonic fin drag rise.** The report has only the single basic configuration through M = 1 (rounds at M 0.598, 0.901, 1.06, 1.32): the peak CD0 = 0.54 at M about 1.06 (Fig 11 curve to 0.535, steep vertical side between 0.9 and 1.0, not resolved by data: "the slope of the curve through M = 1 and the peak value are not well defined because of insufficient data", p. 11). There is no fin-on/fin-off split.

## Uncertainty

`uncertainty` is the quadrature sum of (a) the report's net faired-curve scatter: "less than +/-2 % of CD at M = 2, +/-10 % at M = 10" (p. 7; read as 2 % up to M 2 and a linear rise to 10 % at M 10), (b) the report's stated +/-25 % accuracy of the drag-due-to-alpha correction (Table I gives ΔCD/CD0 for each round; 0.25 x that), (c) the stated systematic error < 1 %, (d) the digitising error 0.0025 in CD (1/2 grid cell scale, 2.5 px at 1075 px per unit of CD, plus the +/-2 px of the zero line); `u_stated=` in each notes cell is (a)-(c) without (d) and without the added assignment terms. Round-to-round (within-round) scatter of Table I (up to +/-10 % at M 7.19) is not added since the same rounds' mean is used. Fig 17 rows: 3 % + 0.003 in quadrature (no per-round information). The registry floor (0.005) binds for none; the report's own uncertainty is 0.003-0.024.

## Reynolds number

Table I values for `basic` (on the 2.50 in length), converted to per metre by dividing by 0.0635 m. Fig 17 rows: not tabulated; `1.47e6*M` per body length (air-off relation of Table I rounds) for M < 3.9 and 7e6 for M > 3.9 (Fig 4 "most of the air-on range held at 7 million"): inferred. Boundary layer: transition Reynolds number about 1.6e6 in still air (Fig 15, 2.9e6 < R < 5e6), the surfaces were polished with jeweler's rouge (roughness uniform, stylus traces Fig 2): the body is transitional/turbulent over most of its length at all test Mach numbers; the models flew ahead of the firing (model skin at room temperature, cold wall).

## Geometry (see `geometry.toml`, Fig 1 of the report, PDF p. 23)

Printed: overall length 2.50 in, nose 1.00 in (fineness 4, tangent ogive of radius 4 1/16 in), diameter 0.250, four cruciform fins of root chord 0.75, tip chord 0.375, tip-to-tip span 0.500, unswept blunt trailing edge in the base plane, thickness ratio 0.04 of the local chord constant (root 0.030, tip 0.015 printed), exposed AR (fins joined) 0.426 stated (0.444 from the drawing). Gaps and judgement calls: (1) fin section: the basic fin is an asymmetric half-wedge (20 deg half angle normal to the LE) with a blunt TE; the registry has no such section, `double_wedge` (sharp LE; blunt TE unrepresented) is used for `basic` and `bevel`, `square` for `blunt`; (2) one fin thickness (0.0225 = 0.04 x the average of root and tip chord) for a tapered thickness; (3) the hole drilled in the base (Fig 1a dashed lines: cavity 1.25 in deep, wall .016) is not representable and its effect on base drag is unknown to the authors (p. 10); (4) models were mostly 75S-T aluminium, a few magnesium alloy: no effect on the geometry; (5) the report notes the 3.13 %-constant-thickness fins of the NOL model of ref. 20-21 differ; not registered.

## `use=reference`

`blunt` M 0.973 (see above). No other row is outside every statistic. The M 7.2 and the angle-of-attack-heavy rows (M 5.33, 5.43 with ΔCD/CD0 0.18-0.20; M 10 with 0.41 and 0.85) are scored with correspondingly larger uncertainties.

## Files

`data.csv` (rows for the registry), `raw.csv` (pixel ordinates and CD0 of each digitised symbol, page 33 at 2x scale and page 38 at 2x scale; calibrations: Fig 11 CD = (803.5 - Y)/1075, M = (X - 273)/108; Fig 17 CD = (692.7 - Y)/980, M = (X - 307.1)/97.2).
