# Geometry — Stoney, NACA RM L53K17: eight fineness-ratio-3 noses on one fin-stabilised body

Source figures: Fig. 1(a) basic configuration, Fig. 1(b) nose shapes (PDF p.12 = printed p.10), text pp.2-5 (PDF pp.4-7).
"P" = printed in the report, "S" = scaled from the drawing, "D" = derived by me from printed numbers.

Eight configurations differ ONLY in the nose meridian (same body, boattail, fins). Data in data.csv are tagged `nose=` in the notes column:
`cone`, `x^3/4`, `x^1/2`, `parabola` (K=1), `3/4P` (K=0.75), `1/2P` (K=0.5), `L-V Haack`, `Von Karman`.

## Overall (all models)
| item | value | basis |
|---|---|---|
| diameter d (max) | 1.5 in (0.0381 m) | P, Fig. 1(a) |
| reference area (Sref, "maximum frontal area") | pi*(0.75 in)^2 = 1.767 in^2 = 1.140e-3 m^2 | D from d; report: Cd = Drag/(q x max frontal area) (p.2) |
| reference length | d = 1.5 in (not stated for moments; only drag reported) | — |
| total length | 18 in = 12 d | P |
| nose | length/d = 3, length 4.5 in, ogive/meridian differs per model (below), sharp tip | P |
| cylinder | length/d = 4, 6.0 in | P |
| conical afterbody (boattail) | length/d = 5, 7.5 in, tapering to base diameter 0.438 d = 0.657 in (base radius 0.3285 in) | P (0.438d printed; lengths printed) |
| boattail half-angle | 3.22 deg computed from printed dims (report text p.5 prints "1.63 deg" — inconsistent with its own drawing; the I01 report gives 3.2 deg for the identical 5-cal, 0.438 afterbody) | D / P-conflict |
| nose-cylinder junction angle (cone nose) | 9.48 deg (P, text p.5); atan(0.75/4.5) = 9.46 deg | P/D |
| base | flat (square cut-off) base, diameter 0.657 in, base area / frontal area = 0.438^2 = 0.192 | D; "cutoff base" text p.5 |
| base pressure coefficient | Cp_base ~ -0.13 inferred from (total - Van Driest turbulent friction) ~ 0.025 at M~0.8; cylinder-afterbody base value -0.125 quoted (ref. 6) | P (text p.5) |
| construction | bodies wood, fins aluminium | P (p.2) |
| surface finish, model mass, c.g. | not stated | — |
| sting / tail nut | none (gun-launched free flight); no protuberances beyond fins mentioned | — |

## Station layout (distance from nose tip)
- 0 to 4.5 in: nose; 4.5 to 10.5 in: cylinder; 10.5 to 18 in: boattail (radius 0.75 -> 0.3285 in).

## Nose meridians (r = local radius / max radius, x = distance from tip / nose length; all P)
- Power series: r = x^n, n = 1 (cone), 3/4, 1/2.
- Parabolic series: r = (2x - K x^2)/(2 - K), K = 1 ("Parabola"), 0.75 ("3/4P"), 0.5 ("1/2P"); cone is K = 0.
- Haack series: r = (1/sqrt(pi)) sqrt(phi - sin(2phi)/2 + C sin^3 phi), phi = acos(1-2x); C = 0 Von Karman (L-D Haack), C = 1/3 L-V Haack.
- Ordinates (inches, R_max = 0.75 in, nose length 4.5 in), computed from the printed equations (D):

| x/l | 0 | 0.1 | 0.2 | 0.3 | 0.4 | 0.5 | 0.6 | 0.7 | 0.8 | 0.9 | 1.0 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| cone | 0 | .075 | .150 | .225 | .300 | .375 | .450 | .525 | .600 | .675 | .750 |
| x^3/4 | 0 | .133 | .224 | .304 | .377 | .446 | .511 | .574 | .634 | .693 | .750 |
| x^1/2 | 0 | .237 | .335 | .411 | .474 | .530 | .581 | .627 | .671 | .712 | .750 |
| parabola K=1 | 0 | .143 | .270 | .382 | .480 | .562 | .630 | .682 | .720 | .742 | .750 |
| 3/4P K=.75 | 0 | .115 | .222 | .320 | .408 | .488 | .558 | .620 | .672 | .716 | .750 |
| 1/2P K=.5 | 0 | .098 | .190 | .278 | .360 | .438 | .510 | .578 | .640 | .698 | .750 |
| Von Karman | 0 | .171 | .283 | .377 | .458 | .530 | .594 | .649 | .695 | .730 | .750 |
| L-V Haack | 0 | .205 | .333 | .433 | .516 | .584 | .639 | .683 | .716 | .739 | .750 |

- Printed nose factors (p.7): friction factor int r dx = 0.500 (cone), .571 (x^3/4), .667 (x^1/2), .667 (K=1), .600 (K=.75), .556 (K=.5), .700 (L-V Haack), .653 (Von Karman); volume factor int r^2 dx = .333, .400, .500, .534, .445, .393, .562, .500 (same order). These match the equations above (checked).

## Fins (3 identical fins, 120 deg apart, one fin pointing up in the end view in Fig. 1(a))
| item | value | basis |
|---|---|---|
| number | 3 | P (Fig. 1(a) end view) |
| root chord (streamwise) | 1.8 in | P (Section A-A) |
| section | symmetric six-sided (double-wedge with flat middle): 0.6 in forward wedge + 0.6 in constant-thickness + 0.6 in aft wedge; max thickness 0.05 in -> t/c = 0.0278; leading and trailing edges drawn sharp (zero thickness) | P dims, S edges (Section A-A is "not to scale") |
| fin-tip radius from axis | 2.38 in (end-view dimension "2.38 in" drawn from axis to tip circle; I read it as the radius of the tip circle) | P, interpretation by me |
| planform | parallelogram (swept, tip chord = root chord ~1.8 in) | S (Fig. 1(a)) |
| leading-edge sweep | ~42 deg scaled from Fig. 1(a); 45 deg is printed for the identical-looking fin in RM L53I01 Fig. 1 | S (K17) / P (I01) |
| exposed span | ~1.8-1.9 in (scaled ~1.9 in; 1.80 in follows from the I01-printed exposed-area/frontal-area = 5.505 for the same fin: 3 x 1.8 x 1.80 = 9.72 in^2 = 5.50 x 1.767) | S + D [INFERENCE that fins are the same as in L53I01] |
| exposed fin area (3 fins) | ~9.7 in^2 ~ 5.5 x frontal area | D (I01 value 5.505) |
| axial position | trailing edge of fin root at about 89% of body length (~16.1 in from nose; ~1.9 in ahead of base) scaled; LE root ~14.3 in from nose. TE extended to the axis would land at ~87% station, which matches the statement in L53I01 (p.3) | S / D |
| mounted on | conical afterbody (boattail); the outboard trailing-edge corner of the tip chord is drawn at the base plane (tip chord TE ~ at x = 18 in) | S (Fig. 1(a)) |

Note: the printed dimension 2.38 in and the drawn exposed span are consistent with a fin root radius ~0.55 in at the fin leading edge (boattail radius at 14.3 in).
Dimensions not stated anywhere: fin leading/trailing edge radii (assumed sharp), surface roughness, fin-body gap/fillet.
