# Geometry: 1/5-scale second stage of a sounding rocket, thick wedge fins (NASA TN D-3182, Models A, B, C)

Source figure: TN D-3182 Fig. 1 (PDF p. 9, report p. 7) and Table I (PDF p. 8, report p. 6).
"printed" = number printed in the report; "derived" = computed from printed numbers; "scaled" = measured off the drawing (about +-3 %).

## Reference quantities (printed, Symbols list p. 2)
- Reference length d = body diameter = 0.5 ft = 6.0 in
- Reference area S = cross-sectional body area = 0.1964 ft^2 (= pi/4 d^2)
- Moment reference point = MODEL BASE (Cm "measured about base of model"), at station l: Model A and C l = 65.9 in = 10.983 cal; Model B l = 61.7 in = 10.283 cal (measured from station 0 = nose tip). Check: Xcp/d = l/d - dCm/dCN agrees with the digitised Xcp (8.79 vs 8.78 at M2.00).
- Station 0 = nose tip. Xcp is in calibers from station 0, positive aft.

## Body
- Nose: "approximately three-quarter power" ogive, length 25.9 in (printed), base radius 3.000 in. Ordinates printed (station in, radius in):
  1.143 .306 | 1.905 .449 | 3.810 .754 | 5.714 1.023 | 7.619 1.278 | 9.524 1.523 | 11.428 1.759 | 13.333 1.986 | 15.238 2.204 | 17.143 2.414 | 19.048 2.614 | 20.952 2.793 | 22.857 2.927 | 23.810 2.970 | 24.000 2.975 | 24.762 2.994 | 25.900 3.000
  (Derived: a pure r = R (x/L)^0.75 is up to 0.23 in thinner at x ~ 19-21 in than these ordinates; a least-squares exponent over the first 21 in is about 0.76; the shape closes smoothly to the cylinder. Use the table, not a pure power law. Tip radius is not blunt in the table: first ordinate 0.306 in at x = 1.143 in.)
- Cylindrical body, diameter 6.0 in (printed "6-inch-diameter cylindrical section"). Model A: overall length 65.9 in (printed), so cylinder = 40.0 in (derived).
- Model B: Model A with "section A" (a 4.2 in long cylindrical slice located at stations 25.9-30.1 in, i.e. immediately behind the nose; printed 4.2 in) removed: overall length 61.7 in (printed), cylinder = 35.8 in (derived). Fin position relative to base unchanged, so fin-to-nose distance is shortened by 4.2 in.
- Model C: Model A body length 65.9 in with fin tips cut (section B removed), see below.
- No boattail or flare, no protuberances (no launch lugs, rails, etc.) shown. Base is blunt/open: model is sting-mounted; the balance sits inside the body and the sting continues from the base (scaled sting outer diameter about 5 in, only ~0.8 d, rough drawing read, +-0.5 in). Base-pressure taps on base annulus and cavity taps inside the model were used for the base-drag correction.
- Strain-gage balance (inside model): forward normal link at station 47.7 in (derived from dimension chain 25.9+4.2+17.6), rear normal link 12.0 in aft of it (printed) at station 59.7 in; axial link centre 0.13 in aft of forward normal link (printed).

## Fins (4 identical wedge fins, cruciform)
Model A and B ("full" fins):
- Planform: trapezoid, root chord 9.15 in (printed), tip chord 6.54 in (printed), span 4.95 in measured from the body surface (printed overall dimension; fin semispan from axis = 7.95 in, derived).
- Leading edge sweep 45 deg (printed, angle between LE and the span direction), LE radius 0.1 in (printed "0.1R"). Trailing edge swept back (derived): TE tip is 2.34 in aft of TE root (9.15 - 6.54 - 4.95 tan45 = -2.34), TE sweep = atan(2.34/4.95) = 25.3 deg. Aspect-ratio of one fin panel (span^2 / area) = 4.95^2 / 38.83 = 0.63 (derived).
- Section: symmetric wedge, included angle 10 deg (printed), sharp to 0.1 in LE radius, blunt trailing edge. Maximum thickness at root trailing edge = 2*9.15*tan5 deg = 1.60 in (derived; scaled directly from the sketch about 1.4 in). t/c (root) about 0.16-0.17. How the wedge thickness is distributed over the swept tip region is not stated; treat as constant 10 deg wedge in the streamwise direction measured from the LE line (assumption).
- Printed "fin planform area" 77.66 in^2 = 2 x 38.83 in^2 (derived: 0.5 (9.15+6.54) 4.95 = 38.83 per panel), i.e. the Table I value is the area of ONE PAIR of opposite fins (two panels), not all four; confirmed by exact match.
- Cant: fins canted 0.8 deg (printed; sense/ which fins not stated). The report notes C_N and C_M are not zero at zero measured alpha, possibly from this cant (8x6 ft tests) or flow angularity (10x10 ft tests).
- Fin position: fins at the aft end of the body; fin root trailing edge at about the model base (scaled from Fig. 1, root TE at station about 64.8-65.9 in; root LE therefore at about station 56-57 in for Model A/C, 52 in for Model B). Not dimensioned in the report.
Model C ("section B" removed = 0.57 in at the fin tip):
- Span 4.38 in (printed), root chord 9.15 in, tip chord = 6.84 in (derived, because the TE is swept; chord drops 0.527 in per inch span), same LE/TE sweep and wedge angle. Printed planform area 70.34 in^2 (pair); derived value 2 x 35.02 = 70.04 in^2 (0.4 % difference, drawing rounding).
- Model B has the same fins as Model A (77.66 in^2).

## Fin roll orientation (Table I)
- Roll 0 deg: "plus" configuration (fins in the pitch and yaw planes, two fins in the angle-of-attack plane).
- Roll 45 deg ("cross"): only run on Model A in the 10x10 ft tunnel.

## Test matrix (Table I / Table II, PDF p. 8)
| Test | Model | Length in | Fin area (pair) in^2 | Roll | Tunnel |
|---|---|---|---|---|---|
| 1 | A | 65.9 | 77.66 | 0 | 10x10 ft |
| 1A | A | 65.9 | 77.66 | 0 | 8x6 ft |
| 2 | A | 65.9 | 77.66 | 45 | 10x10 ft |
| 3 | B | 61.7 | 77.66 | 0 | 10x10 ft |
| 4 | C | 65.9 | 70.34 | 0 | 10x10 ft |
Mach numbers: 10x10 ft: 2.00, 2.09 (Model A, 0 deg roll only), 2.38, 2.78, 3.17, 3.47; 8x6 ft: 1.79, 1.88, 1.98, 2.08 (Model A, 0 deg roll only).
Model A 45 deg roll: 2.00, 2.38, 2.78, 3.17, 3.47. Models B, C: 2.00, 2.38, 2.78, 3.17, 3.47 (Fig. 5 symbols).
Angle of attack range -3 to 10 deg.
