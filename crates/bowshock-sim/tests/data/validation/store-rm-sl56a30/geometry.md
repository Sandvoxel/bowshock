# Geometry: NAA 255-inch fin-stabilised external store, 0.15-scale wind-tunnel model (Fischetti, NACA RM SL56A30)

Legend: **[P]** = printed in the report (text, Table I or dimension on Fig. 1); **[S]** = read from the drawing by scaling (Fig. 1, PDF p.12, scaled at 5x render) or derived from printed numbers.
Units: inches (model scale, 0.15 x full scale); full-scale store was 255 in. All stations are measured from the nose tip, positive aft.

## Body (axisymmetric, no boattail flare — a smooth ogive-like nose, long maximum-diameter region, rear taper)
- Maximum radius 2.474 in at station 14.25 (2.469 at 15.75) [P, Table I]; Fig. 1 labels r_max = 2.48 in [P]. Max diameter d = 4.948 in (used here; 4.96 in if 2.48 is used).
- Nose: blunt, nose-tip radius 0.227 in [P, Table I footnote]; there is no cone/ogive formula — use the ordinates below [P].
- Full lofted body length 38.25 in (last Table I ordinate; fineness 7.73 [P] = 38.25/4.948). The model body was **cut off at station 36.55 in** to take the sting [P]; the fineness of the cut body is printed as 7.58 [P] (this equals L/d = 37.5/4.948, not 36.55/4.948 = 7.39: the report's value is quoted as printed).
- Base at the cut: radius interpolated from Table I at x = 36.55: 0.528 in [S, derived]; printed base area S_b = 0.0058 ft^2 [P] (= radius 0.516 in) — annular, because the sting enters the base.
- Rear taper: radius falls 2.127 (x=24.75) -> 1.271 (32.25) -> 0.759 (35.25) -> 0.492 (36.75) -> 0.225 (38.25).

### Table I — body ordinates [P] (distance from nose, radius), in
```
x      r        x      r        x      r        x      r
0      0        2.25   .843     15.75  2.469    29.25  1.673
0.15   .214     3.00   1.034    17.25  2.448    30.75  1.484
0.30   .263     3.75   1.209    18.75  2.415    32.25  1.271
0.45   .311     4.50   1.373    20.25  2.370    33.75  1.026
0.60   .359     5.25   1.530    21.75  2.313    35.25  .759
0.75   .406     6.75   1.820    23.25  2.235    36.75  .492
0.90   .453     8.25   2.067    24.75  2.127    38.25  .225
1.05   .498     9.75   2.252    26.25  1.995
1.20   .544     11.25  2.363    27.75  1.844
1.35   .588     12.75  2.436
1.50   .633     14.25  2.474
1.65   .675
1.80   .719
1.95   .761
2.10   .802
```
(Stations 0.15-in spaced to x = 2.25, 0.75-in spaced 3.00-5.25, 1.5-in spaced thereafter.)

## Reference quantities [P]
- Reference area S = 0.134 ft^2 (= pi*2.474^2 = 19.2 in^2, body max cross-section) [P]. Base area S_b = 0.0058 ft^2 [P].
- Reference length L = 37.50 in (used for Reynolds number and for C_m: Moment/(q S L)) [P]. (L is the length of the original-scale store with a lower-fineness nose, 250 in full scale; the Table I body is 38.25 in long.)
- Moment reference point: store centre of gravity at **station 15.75 in** (= 0.42 L = 3.18 d from the nose) [P, Fig. 1 label].
- Coefficients are in **wind axes** (CL, CD) [P]. No normal/axial-force coefficients are given.
- x in the Xcp panel (Fig. 12) is distance from CG, positive FORWARD, divided by L. Conversion used in data.csv: Xcp_cal_from_nose = (15.75 - 37.5*x/L)/4.948.

## Fins — 4 fins, cruciform
- Planform (basic fin; dimensions on Fig. 1 fin detail, measured from the body centre-line, i.e. the root chord and span include the portion inside the body): root chord 5.70 in [P, "570" with lost decimal point in the scan = 5.70], tip chord 1.88 in [P], span from centre-line 3.45 in [P], LE sweep 48 deg [P], taper ratio 0.329 [P] (1.88/5.70 = 0.330), aspect ratio 1.82 [P] (based on total area and span of two fins: 2 x 3.45 = 6.90 in span, two-fin area 2 x 0.5 x (5.70+1.88) x 3.45 = 26.2 in^2: 6.90^2/26.2 = 1.82 — consistent).
- Trailing edge: straight and perpendicular to the body axis (zero TE sweep) [S, Fig. 1]; TE of the fin at **station 38.25 in** [S: the fin TE lines up with the "Station 38.25" line of Fig. 1], i.e. 1.70 in behind the cut-off body base at 36.55 in. The extrapolated LE reaches the centre-line at station 32.55 in (= 38.25 - 5.70) [S]; the LE meets the body surface at about station 33.7 in [S] (about 4.6 in of root chord on the body).
- Mid-chord/hinge lines are drawn at 30% and 70% chord [P].
- Section: symmetric double wedge with constant streamwise thickness ratio 6 percent between the 30% and 70% chord lines [P] (i.e. a flat-topped / hexagonal-type section, max thickness 0.06 c; at the tip chord 1.88 in this is 0.113 in). LE and TE thickness are not stated; the drawing shows sharp edges [S].
- About 2 percent of the total fin area was cut away to clear the sting [P].
- Fin orientation: basic store phi = 45 deg (fins in an X, 45 deg from the plane of the mounting lugs) [P]; phi = 0 deg (fins aligned with the lug plane, "orientated with the body axes") also tested without lugs [P].
- Fin-aspect-ratio variant ("larger fins"): a 0.675-in span extension added at the tip [P]: span from centre-line 3.45 + 0.675 = 4.125 in (Fig. 1 prints 4.13 [P]); AR = 2.41 [P]; taper ratio 0.196 [P] -> tip chord 0.196 x 5.70 = 1.12 in [derived from printed taper; the scaled drawing gives about 1.04 in]; LE keeps the same 48 deg sweep [S]; same TE station [S]; same section thickness ratio assumed [INFERENCE, not stated].

## Protuberances — 2 mounting lugs (top of the store, in the lug plane) [P, Fig. 1]
- Forward lug at station 18.01 in: 0.23 in wide (athwartship) x 0.32 in high [P]; streamwise length not dimensioned.
- Rearward lug at station 22.51 in: 0.23 in wide x 0.34 in high, streamwise thickness 0.09 in at the tip widening to 0.19 in at the body [P].
- The "basic store" = body + 2 lugs + 4 fins at phi = 45 deg [P]. Fig. 7 (fin orientation) is explicitly 'without mounting lugs'; whether the lugs were on for the fixed-transition (Fig. 8) and larger-fin (Fig. 9) runs is not stated (both are named 'basic store ...').

## Sting / support
- Sting-mounted on a six-component strain-gauge balance; the sting enters the cut-off base (Fig. 1, Fig. 2). Fins pass close to the sting; a fouling band was fitted to detect contact [P]. Sting length/diameter are not given in the text; the drawing shows a sting of roughly 0.6 in diameter [S, rough].
- Nose fairing: a small discrepancy between the fairing of the nose radius and the specified coordinates was found after the 8-ft transonic tunnel tests; later 8-ft Pressure-Tunnel tests used the corrected nose [P]. Figs 6, 7, 10 = original nose fairing; Figs 8, 9 = correct nose fairing.

## Configurations that appear in data.csv (notes column "config=")
1. BASIC STORE (original nose fairing, lugs on, fins AR 1.82, phi 45 deg) — Fig. 12 solid curves.
2. BASIC STORE WITH LARGER FINS (AR 2.41, correct nose fairing) — Fig. 12 long-short dash curves.
3. STORE BODY ALONE (no fins, no lugs, original nose fairing) — Fig. 12 dash-dot curves (Xcp, CD0 only).
Not extracted (see source.md): fixed-transition variant, fin orientation phi=0, lugs-off.
