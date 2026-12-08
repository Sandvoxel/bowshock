# Trailblazer II 3-stage rocket, 1/12.4-scale (0.081) wind-tunnel model — NASA TN D-1786

Tags: **[P]** = printed number (text/dimensioned drawing), **[D]** = arithmetic from printed numbers, **[S]** = scaled from a drawing (pixel measurement on fig. 3, uncertainty stated). All lengths in inches at **model scale** (full scale = x12.4). Station = axial distance from nose tip, aft positive (printed in fig. 3 as "station" circles).

## Reference quantities
- Reference diameter d = 2.501 in [P] (first-stage body). Reference area S = 0.03416 ft^2 [P] (pi/4 d^2 = 0.03412 ft^2 [D]).
- Moment reference point: station 34.555 in [P] = 0.692 of model length = 13.82 d (= c.g. of loaded full-scale vehicle). Moment reference length = d.
- Model length, nose tip to motor-nozzle exit: 49.908 in [P, fig. 3] = 19.96 d [D].
- Coefficients: CN = N/qS; CA = A/qS; CM = M/(qSd); CD = CA cos a + CN sin a; CL = CN cos a - CA sin a (body-axis system, fig. 1). Cm negative with positive alpha = stable.

## Body (stations from fig. 3 [P]; diameters printed)
| Segment | x start | x end | dia start | dia end | Note |
|---|---|---|---|---|---|
| Nose, spherical segment + 17 deg cone frustum | 0 | 1.613 | 0 (R=0.403 [P]) | 1.613 | text: "hemispherical segment tangent to a 17 deg cone frustum"; sphere radius 0.403 in [P]; cone half-angle back-computed from tangent point = 17.6 deg [D] |
| Velocity-package tube (~1 deg half-angle cone) | 1.613 | 12.177 | 1.613 | 1.935 | text "approximately 1 deg half-angle" [P]; computed 0.87 deg [D] |
| Inverse-cone adapter (boattail-like convergence) | 12.177 | 14.597 | 1.935 | 1.215 | half-angle 8.5 deg [D] |
| Second-stage cylinder | 14.597 | 29.165 | 1.215 | 1.215 | |
| First-stage adapter (cone frustum, fig. 5) | 29.165 | 31.215 | 1.215 | 2.500 | length 2.050 [P] |
| First-stage cylinder | 31.215 | aft end | 2.501 | 2.501 | aft end of body proper not dimensioned; hidden behind fins in fig. 3 (~49.2-49.6, [S] +-0.3 in) |

Velocity-package max dia 1.935 in is larger than the second stage (1.215), hence the inverse cone. Model is sting-mounted through the base (internal 6-component strain-gage balance); sting dimensions not given.
Fixed transition: annular carborundum roughness strip 0.1 in wide at 1.28 in from the nose [P].

## First-stage fins (4, cruciform, cant 0, "modified double-wedge", fig. 4 [P] unless noted)
Fin root-chord station [S from fig. 3, +-0.3 in; fig. 3 prints a 47.558 mid-root reference line]: root LE ~45.5, root TE ~49.6 (12-sq-ft fin). Fins of the other two sets are not separately located in the report (assumed same root TE).
Planform is a trapezoid (leading-edge sweep 18 deg 24' [P]; trailing-edge sweep equal, 18.4 deg [D], so tip chord is centred) with the root trailing-edge corner clipped (0.403 in horizontal x 38 deg for the large fins, 0.250 in for the 10-sq-ft A=1.5 fin). Root chord below is the virtual (unclipped) value as dimensioned; chord at body = value - clip.

| Set | exposed span | root chord (virtual) | tip chord | root clip | exposed area/panel (full scale printed) | exposed AR | max-thickness flat chord root / tip | thickness root / tip |
|---|---|---|---|---|---|---|---|---|
| 12-sq-ft, A=1.5 | 4.116 | 4.107 | 1.369 | 0.403 @38 deg | 12 ft^2 [P] = 11.21 in^2 model [D] | 1.5 [P] | 2.171 / 1.069 | 0.242 / 0.055 |
| 10-sq-ft, A=0.985 (tips clipped from first set) | 3.019 | 4.107 | 2.098 | 0.403 @38 deg | 10 ft^2 [P] = 9.30 in^2 [D] | 0.985 [P] | 2.171 / 1.362 | 0.242 / 0.105 |
| 10-sq-ft, A=1.5 | 3.750 | 3.750 | 1.250 | 0.250 @38 deg | 10 ft^2 [P] = 9.35 in^2 [D] | 1.5 [P] | 1.982 / 0.976 | 0.220 / 0.050 |

Section (fig. 4, B-B/D-D/F-F): symmetric hexagonal ("modified double wedge"): sharp-drawn leading and trailing edges (no LE/TE thickness stated), constant-thickness middle portion of the chord above, wedges fore and aft (root wedge length (4.107-2.171)/2 = 0.968 in each, half-angle ~7.1 deg [D]). Thickness ratio (root) 5.9 % / 5.9 % / 5.9 % [D]. Tip sections A-A/C-C/E-E are the same shape at tip chord.
Areas/AR re-computed from the dimensions: 11.2 in^2 x 12.4^2 = 12.0 ft^2; AR = 1.50 / 0.98 / 1.50 [D] — consistent with the printed values.

## Second-stage fins (4, cruciform, aligned with first-stage fins, 4-sq-ft full-scale, fig. 5 [P])
Root chord 2.368, tip chord 1.135, exposed span 2.137, LE sweep 30 deg [P] (TE unswept [D]; 0.5(2.368+1.135)2.137 = 3.74 in^2 = 4.0 ft^2 full scale [D]). Single-wedge section, half-angle 4 deg [P], blunt trailing edge: thickness at TE 0.331 (root) / 0.159 (tip) [P]; sharp LE. Root TE at station 29.165 [S, +-0.1 in] -> root LE ~26.80 [D].

## Protuberances
- 2 auxiliary first-stage rocket motors on opposite sides (upper-left and lower-right quadrants viewed from rear with fins in vertical/horizontal planes [P text]); radial offset not dimensioned. Fig. 5: overall length 9.049, nose cone 0.998, cylinder to nozzle start 7.307, nozzle 0.744, diameters 0.832 (end view circle) and 0.726 (aft) [P; which diameter belongs to which section not unambiguous in the figure]. In fig. 3: stations 41.857 (cone base) -> 49.164 (end of cylinder) -> 49.908 (nozzle exit) [P], so cone tip ~40.86 [D].
- 2 launching lugs on the first-stage adapter: 0.50 in long x 0.12 in wide, axial station 30.305 to 30.805 [P/D] (0.41 in forward of adapter end 31.215), 40 deg apart in the end view [P]; height above surface not given.
- Roughness strip at 1.28 in (above).

## Full-scale equivalents [D] (x12.4)
First-stage dia 31.0 in; second-stage 15.1 in; velocity package 24.0 in; total length ~619 in (51.6 ft); c.g. at 428 in.
