# Hart RM L52E06 — ogive-cylinder body (fineness 11), free-flight, configurations A–G

All lengths in inches (model scale = full flight-test vehicle; 5.00-in diameter). "P" = printed in report, "C" = computed here from printed numbers, "S" = scaled from a drawing.

## Reference quantities
| item | value | basis |
|---|---|---|
| Body diameter d | 5.00 in | P (Fig. 1b, text Table I) |
| Reference area S (CD, CA, base coefficients) | 19.635 in^2 = pi/4 * 5.00^2 (body frontal area) | P that coefficients use "body frontal area" (Symbols); value C |
| Reference length | body length 55.06 in = 4.588 ft is the Reynolds-number length (symbol list: "l, body length"); no moment data in this report | P |
| Fin-drag coefficient (Fig. 11 only, not in data.csv) | based on *exposed fin plan-form area* | P |

## Body (all configurations)
* Ogival nose, fineness 3.5 (blends into the cylinder at station 17.50; exact ogive type not named): length 17.50 in (3.50 cal), base radius 2.50 in — P (text "fineness-ratio-3.5 ogival nose", Fig. 1b station 17.50).
* Cylinder: station 17.50 to 55.06 (length 37.56 in, d = 5.00 in) — P. Overall body length 55.06 in (fineness 11.01) — P.
* Nose coordinates (Table I, PDF p.10 / report p.9) — P, tabulated:

| station x (in) | radius r (in) |
|---|---|
| 0 | 0 |
| 1.00 | 0.25 |
| 2.00 | 0.48 |
| 3.00 | 0.71 |
| 4.25 | 0.99 |
| 5.00 | 1.15 |
| 7.50 | 1.58 |
| 10.00 | 1.96 |
| 12.50 | 2.26 |
| 15.00 | 2.44 |
| 17.50 | 2.50 |
| 55.06 | 2.50 (end of cylinder) |

  Note (C): the table is *slimmer* than a pure tangent ogive of the same length/diameter (tangent ogive, rho = 62.5 in, gives r = 0.283 at x = 1, 1.237 at x = 5, 2.048 at x = 10, 2.450 at x = 15). Rebuild from the table, not from the textbook formula. Tip is sharp (r = 0 at x = 0); tip radius is not stated.
* Structure/surface: thin balsa-wood cylindrical shell with plywood bulkheads; metal parts polished, wood sanded and clear-lacquered, plastic filler to remove indentations ("smooth and fair") — P (text p.3).
* Centre of gravity (finless models, ballasted so they fly stably): station 9.7 in for A and D, station 0.25 in for F — P (text p.3). Fin-stabilised models C, E, G: CG not stated.

## Base (the important non-standard feature)
* Fig. 1(b) end view: annulus with outer diameter 5.00 in and an inner circle dimensioned "3" (3-in diameter) — P. The shell is hollow; base pressures were measured on the **rim** (annular rim orifice, 1 in wide ring between d = 3 and d = 5) and **inside the hollow body (center base)** — P (text p.4, "pressures on the rim of the base and inside the hollow body").
* Fig. 8 base-drag coefficient for A equals 0.64*(-Cpb_rim) + 0.36*(-Cpb_center) (checked numerically: 0.64*0.1767 + 0.36*0.1232 = 0.1574 vs Fig. 8 0.156), i.e. rim annulus area 12.57 in^2 (64 %) and 3-in-dia centre area 7.07 in^2 (36 %) — C, consistent with the printed end view. Depth/shape of the cavity behind the centre orifice is **not stated**: the "flat base" is therefore a flat annular rim plus a 3-in-dia central region exposed to the hollow interior. Treat A, D, F as "base with 3-in-dia central opening", not a solid flat disc.

## Fins (configurations C, E, G) — Fig. 1(c), PDF p.12 / report p.11
* Number: 4, equally spaced (cruciform, in "+" orientation in end view) — P.
* Planform: LE swept back 45 deg (P); root chord 8.38 in (P), tip chord 1.38 in (P); exposed aspect ratio 1.43 (P).
* Root-chord station: LE at x = 46.44, TE at x = 54.82; tip LE at x = 53.44, tip TE at x = 54.82 — P (Fig. 1c labels). TE is therefore unswept (root TE = tip TE = 54.82) and lies 0.24 in forward of the base plane (x = 55.06) — C.
* Exposed span per fin = 53.44 - 46.44 = 7.00 in (= 8.38 - 1.38 for 45 deg LE) — C; tip radius from axis 9.50 in (= 2.50 + 7.00) — P (end view dimension "9.50"); tip-to-tip span 19.0 in — C.
* Exposed area per fin = (8.38 + 1.38)/2 * 7.00 = 34.16 in^2 (AR check: 7.00^2/34.16 = 1.43, matches printed) — C. Four fins: 136.6 in^2 = 6.96 S — C.
* Section: thin flat-sided "rectangular" section with rounded leading edge and blunt (square) trailing edge, thickness 0.091 in (P, text p.3); t/c = 0.0109 at root, 0.066 at tip — C. LE radius not stated (half-thickness 0.0455 if fully rounded — [INFERENCE]). No fillets mentioned.
* Fins are mounted on the cylinder with the root-chord TE almost flush with the base plane; a thin line along the body in Fig. 1(a) at the fin root (config C/E/G) is the fin root chord.

## Protuberances / appendages
* **Rocket tail nut (configs D, E, F, G)** — Fig. 1(f), P: cylinder 1.2 in long aft of station 55.06 (to x = 56.26), outer diameter 3.5 in; end view also shows a 3.0-in-diameter inner circle (dimension "3.0"); hollow/solid interior not stated. Configs A and C have no nut.
* **Nose sting (configs F, G)** — Fig. 1(d), P/S: 1.00-in-diameter cylinder extending 26 in ahead of "station 0" (station -26 at its tip), conical tip with "the same angle as the nose tip it replaced" (text p.3); text calls it "approximately five body diameters in length". Weighted with lead. It replaces the ogive tip; the exact junction/fairing with the ogive is only as drawn (S) — the ogive appears to start at the sting diameter and follow the Table I contour. Cone apex angle not printed.
* **Rear-support sting (config B only)** — Fig. 1(e), P: 3.00-in-diameter cylinder from station 55.06 to 67.06, then a conical flare to 5.00-in diameter at station 71.06 (the booster thrust tube, made "to resemble a wind-tunnel rear-support sting"). Existed only before booster separation; no drag data for it, only rim-base pressure (Fig. 6).
* Booster (finless configs): modified HVAR rocket attached via a steel thrust tube through the hollow body; drag data are taken only after separation (coasting).

## Configuration key
| cfg | description | data in this report |
|---|---|---|
| A | finless body, no appendages (post-separation of base-pressure flight) | CD (Fig 9), Cpb rim/center (Figs 6-7), CD_B (Fig 8), fore drag (Fig 12) |
| B | A before booster separation, with 3-in rear-support sting | rim Cpb (Fig 6) |
| C | body + 4 fins, no tail nut (ref. 4 data re-plotted) | Cpb rim/center (Fig 7), CD_B (Fig 8) |
| D | finless body + tail nut | CD (Fig 9) |
| E | 4 fins + tail nut (ref. 3 data re-plotted) | CD (Fig 10, priority config) |
| F | finless body + tail nut + nose sting | CD (Fig 9) |
| G | 4 fins + tail nut + nose sting | CD (Fig 10) |

## Printed vs scaled summary
Printed: all dimensions with a number above (Table I, Fig. 1 labels, text). Computed from printed numbers: exposed span, fin area, ratios, nose-vs-tangent-ogive comparison, rim/centre area split. Scaled from drawings (low confidence, only qualitative): nose-sting tip cone and ogive/sting junction (Fig. 1d), nut interior (Fig. 1f), cavity depth behind base (not drawn).
