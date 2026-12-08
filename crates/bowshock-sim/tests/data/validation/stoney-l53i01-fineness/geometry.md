# Geometry — Stoney, NACA RM L53I01: parabolic-arc nose + cylinder, flat base, three fineness ratios (8.91, 10.63, 12.13)

Source figures: Fig. 1 test configurations (PDF p.15 = printed p.14), text "Models and Data Reduction" (printed p.3 = PDF p.4).
"P" = printed in the report, "S" = scaled from drawing, "D" = derived by me from printed numbers.

data.csv contains ONLY the three flat-base (Rb/Rm = 1.000, i.e. cylindrical afterbody to a square base) configurations. The report also tested 0.700, 0.438 and 0 base-radius parabolic afterbodies (and conical ones) at afterbody l/d = 1.78, 3.50, 5.00; those curves (Figs. 3-4) are not in data.csv.

## Overall
| item | value | basis |
|---|---|---|
| diameter d | 1.5 in (0.0381 m); R_m = 0.75 in | P (Fig. 1 "1.5 in diam.") |
| reference area (Sref) | pi (0.75)^2 = 1.767 in^2 (frontal area of max cross-section) | D; Cd = Drag/(q pi R_m^2) (symbols p.2) |
| nose | parabolic arc, length l/d = 7.13 (10.695 in), r/R_m = 1 - (x/l)^2 with x measured from the max-diameter station (nose tangent to cylinder, sharp tip, tip half-angle atan(2 R_m / l) = 7.98 deg) | P (p.3 equation; l/d printed in Fig. 1) |
| afterbody (flat-base case) | cylinder of the max diameter, length l/d = 1.78, 3.50 or 5.00 (2.67, 5.25, 7.50 in) | P |
| total length | 13.36 in (short, fineness 8.91), 15.96 in (medium, 10.63), 18.20 in (long, 12.13) | P (Fig. 1) |
| base | flat, full diameter (Rb/Rm = 1.000), base area = frontal area, no sting | P |
| construction | short and medium bodies all metal; long bodies wood forebody + wood and metal afterbody; fins metal | P (p.3) |
| surface finish, mass | not stated | — |

Nose ordinates (D, from printed equation), x = distance FORWARD of the max-diameter (nose-cylinder junction) station, R_m = 0.75 in, l = 10.695 in (x = l is the tip):

| x from junction (in) | 0 | 1.07 | 2.14 | 3.21 | 4.28 | 5.35 | 6.42 | 7.49 | 8.56 | 9.63 | 10.695 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| r (in) | 0.750 | 0.742 | 0.720 | 0.682 | 0.630 | 0.562 | 0.480 | 0.382 | 0.270 | 0.142 | 0 |
(x = 0 is the cylinder junction with r = R_m; the nose is tangent to the cylinder there.)

## Fins (3 fins, 120 deg; identical on all models)
| item | value | basis |
|---|---|---|
| number | 3 | P (end view Fig. 1) |
| exposed fin area / body frontal area | 5.505 (total of the three fins) | P (p.3: "ratio of their exposed area to the frontal area of the body was 5.505") |
| exposed fin area | ~9.73 in^2 total (~3.24 in^2 per fin) | D |
| root chord | 1.8 in | P (Section A-A) |
| section | symmetric six-sided: 0.6 in wedge + 0.6 in flat + 0.6 in wedge, max thickness 0.05 in, t/c = 0.0278 | P (Section A-A "all models"; t/c 0.0278 printed on p.6); leading/trailing edges sharp as drawn (S) |
| leading-edge sweep | 45 deg | P (Fig. 1) |
| planform | parallelogram, tip chord = root chord = 1.8 in | S (Fig. 1) |
| exposed span | ~1.80 in (3 x 1.8 x 1.80 = 9.72 in^2 = 5.50 x 1.767) | D from 5.505 and chord [INFERENCE that planform is an exact parallelogram] |
| tip radius | ~2.5 in ("~ 2.5 in rad.", approximate symbol printed) -> 0.75 + 1.8 = 2.55 | P approx / D |
| axial position | "trailing edges of all fins intersected the body center line at about the 87-percent body station" (extension of the swept TE to the axis); with 45 deg sweep and r = 0.75 in, the root TE is at 0.87 L + 0.75 in: 12.4, 14.6, 16.6 in from the nose (short, medium, long); root LE 1.8 in forward of that (10.6, 12.8, 14.8 in). Scaled drawing agrees (~91-93 percent L at root TE). | P + D |
| fin location relative to body | on the cylindrical afterbody (flat-base case), root LE at about the nose-cylinder junction for the short model (10.695 in) | S |

Not stated: fin LE/TE radius, fillets, fin-body gap, surface roughness, model weight.
