# NACA RM-10 missile with fins, 0.050-scale wind-tunnel model (NACA RM L52J23a, Coletti)

All lengths in inches at MODEL scale (0.050 of full size; full-size body diameter 12 in). "P" = printed on Fig. 1 or in text, "S" = scaled from the Fig. 1 drawing (page 15 of the PDF, 4-6x render, scale from the printed 4.500/6.450/7.325 dimension lines), "D" = derived by arithmetic from printed values.

## Body (parabolic-arc body of revolution, no cylinder)
- Profile: r = 0.1333 x - 0.0148 x^2 (r, x in inches, x from the nose tip) (P, Fig. 1). Pointed nose, r(0)=0, nose-tip half-angle = atan(0.1333) = 7.6 deg (D). Maximum radius at x = 0.1333/(2*0.0148) = 4.50 in (D; agrees with printed 4.500 dimension).
- Maximum diameter d_max = 0.600 in (P) at x = 4.500 in (P) = 7.5 calibers from nose. Basic (full) body fineness ratio 15 (9.0 in long, P text); the rear part was removed (to accommodate the rocket motor in the free-flight missile), leaving
- Actual body length L = 7.325 in (P, Fig. 1 dimension line to the base) = 12.2 calibers (P text: "actual fineness ratio of 12.2"). No boattail transition: the parabola simply continues to the truncated base.
- Base diameter d_b = 0.368 in (P, Fig. 1; the profile equation gives 0.365 in at x = 7.325, D). Body radius at fin-root LE (x=6.450): 0.244 in (D from profile equation).
- Base: flat, annular around sting shield (sting-shield gap to the base about 0.004 in, P text).
- Protuberances: a small flush angle-of-attack mirror near the base (P text, Fig. 1); no other protuberances. A sting shield (cone of half-angle given below) extends up to the model base, fixed to the balance (not part of the missile).

## Fins (4, cruciform, 90 deg apart, at the rear of the body)
- Planform: parallelogram (taper ratio 1.0, P text) with LE sweep 60 deg (P), i.e. LE at 30 deg to the body axis; TE parallel to LE; tip chord parallel to the axis.
- Fin LE-root station x = 6.450 in from nose (P, Fig. 1) = 10.75 calibers; fin tip trailing corner is aft of the body base.
- Tip radius from body axis = 0.895 in (P, "0.895 radius" on the Fig. 1 end view) -> tip-to-tip span 1.79 in = 2.98 calibers (D). Exposed semi-span = 0.895 - r_root = 0.65 in at the LE root, 0.71 in at the base (D).
- Fin chord: printed dimension 0.453 in is measured NORMAL to the leading edge (distance LE to parallel TE) (P, my reading of the dimension arrows); streamwise (axial) chord then = 0.453/sin(30 deg) = 0.906 in (D). Scaling the drawing gives 0.83-0.88 in (S), and 7.325 - 6.450 = 0.875 in (P) is the LE-root-to-base distance. Use axial chord = 0.88 +- 0.03 in (root chord = tip chord).
- LE axial extent root-to-tip = (0.895-0.244)*tan 60 deg = 1.13 in (D; drawing S: 1.09 in).
- Exposed planform area per fin ~ 0.59 in^2 (D: 0.906 x 0.651); 4 fins ~ 2.4 in^2 (about 8.3 A_ref).
- Section: 10-percent-thick circular-arc (biconvex) section normal to the LE (P); thickness = 0.045 in (D, 10% of the 0.453 normal chord); sharp LE and TE.
- Fin orientation in the test: fins rolled 45 deg to the plane of angle of attack (P text, Fig. 1 end view). (In the Lewis tests of ref. 2 the fins were in the pitch/yaw planes; the report states that lift and moment are roll-independent to first order.)
- Fin-body juncture: the fin LE root begins at x = 6.450 in, where the body is already tapering (r = 0.244 in -> 0.182 in at base); fin TE meets the body just ahead of the base (S: about 0.05 in ahead).

## Reference quantities
- Reference area A = max body cross-section = pi/4 * 0.600^2 = 0.2827 in^2 (P text: A = maximum cross-section area).
- Reference diameter d = 0.600 in (used for calibers of Xcp).
- Moment reference point: station of maximum body diameter, x = 4.500 in = 7.50 calibers from nose (P).
- Cm = Moment/(q A L) with L = body length. L is not numerically stated in the OCR symbol list; L = 7.325 in (12.2 d) is confirmed from the report's own Xcp and Cm/CL values (Xcp = 7.5 - (Cm/CN)(L/d) reproduces the plotted 10.5 calibers at alpha = 4 deg only for L/d ~ 12) [INFERENCE, consistent to ~3%].
- Re quoted on body length 7.325 in (Re = 2.66e6; equals 4.36e6 per ft or 14.3e6 per m).

## Sting shield (tunnel support, interference parameter)
| d_s (in) | cone half-angle theta (deg) | d_s/d_b |
|---|---|---|
| 0.180 | 14.5 | 0.49 |
| 0.263 | 13 | 0.72 |
| 0.365 | 11 | 0.99 |
(P, Fig. 1 table; theta is the sting-shield cone angle as labelled on the drawing.) Angle-of-attack runs: d_s/d_b = 0.72 and 0.99 only; alpha = 0 runs: all three.
