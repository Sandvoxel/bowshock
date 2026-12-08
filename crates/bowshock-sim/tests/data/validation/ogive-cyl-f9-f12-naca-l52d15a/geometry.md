# Fineness-ratio-9 and -12 ogive-cylinder bodies, alone and with two fins (NACA RM L52D15a, Ulmann & Dunning)

NOT a four-fin rocket: the models are bodies of revolution tested ALONE (body-only dataset) and with TWO planar fins (a horizontal pair, in a plane perpendicular to the angle-of-attack plane, i.e. fins act as a lifting tail in pitch) of three planforms. All dimensions in inches (model scale; the models are small wind-tunnel models, body diameter 1.000 in). "P" = printed on Fig. 1 (PDF p.11) or in the text, "D" = derived by arithmetic from printed values, "S" = scaled from the drawing.

## Body (both fineness ratios share the nose)
- Diameter d = 1.000 in (P: "1-inch-diameter cylinder").
- Nose: ogive formed by "one-half of an arc of radius 9.431 in and chord 6.06 in" (P, text and Fig. 1). The 9.431 in radius, the half-chord 3.030 in (P, Fig. 1) and the 8.930 in dimension (P) = 9.431 - 0.500 identify this as a TANGENT OGIVE with tangent (generating-arc) radius 9.431 calibers, nose length 3.030 in = 3.03 calibers (the base radius check: 9.431 - sqrt(9.431^2 - 3.030^2) = 0.500, D). Pointed tip; tip half-angle = acos(8.931/9.431) = 18.7 deg (D). (The 6.06 in "chord" is the chord of the full symmetric lens, i.e. twice the nose length.)
- Cylindrical afterbody: length 5.970 in for fineness ratio 9, 8.970 in for fineness ratio 12 (P text) -> total body length L = 9.0 in (L/d = 9) and 12.0 in (L/d = 12) (P, Fig. 1).
- Base: flat, base diameter = d (no boattail, no transition). Sting: 3/8-inch-diameter sting (P, Fig. 1), extending 5.25 in aft from the base before flaring to a 1 in cylindrical support (S from drawing) (base-to-sting diameter ratio 0.375 -> base-drag/sting interference present but not quantified in the report).
- No protuberances.

## Fins (two per model, planar, tested only on this body shape; trailing edge flush with the body base)
- All three fins: exposed planform area 2.37 in^2 each (4.74 in^2 for the pair) (P), flat plates 0.1 in thick (P, "fin thickness 0.1 for all fins") with a symmetric leading-edge wedge 9/16 in long measured parallel to the body axis (P, "9/16"; the text OCR says "9/16-inch"), TE normal to the body axis and at the body base (P text: "trailing edges ... normal to the body axis and ... even with the base of the body"). TE is a blunt 0.1 in flat (my reading of the thickness drawing). Fin section = flat plate with wedge LE.
- Fin dimensions below are EXPOSED (measured from the body surface); radial station of the tip from the axis = 0.5 + span.

| Fin | exposed span (in) | root chord | tip chord | LE sweep | exposed area | LE root station F9 / F12 (in from nose) |
|---|---|---|---|---|---|---|
| Rectangular | 1.126 (P) | 2.102 (P) | 2.102 | 0 deg (LE normal to axis) | 2.367 (D, printed 2.37) | 6.898 / 9.898 (D) |
| Half-delta | 1.126 (P) | 4.204 (P) | 0 (pointed tip) | 75 deg (P) | 2.367 (D) | 4.796 / 7.796 (D) |
| X-2 type trapezoid | 1.680 (P) | 2.126 (P) | 0.693 (P) | ~40.5 deg (P text; D: atan(1.433/1.680) = 40.5) | 2.368 (D) | 6.874 / 9.874 (D) |
- The report's "aspect ratio" (1.072 rectangular and delta, 2.384 trapezoid) is (2 x exposed span)^2 / (4.74 in^2), i.e. exposed pair treated as one wing (D, checked). Per-fin exposed aspect ratio is then 0.536 (rect, delta) and 1.19 (X-2) (D).
- The X-2 fin duplicates the vertical stabiliser of the Bell X-2 aircraft; its root chord / body length (for fineness ratio 9) equals that of the X-2 airplane (P text).
- Orientation: "fins oriented in a plane perpendicular to the angle-of-attack plane" (P text); i.e. as a horizontal tail when pitched in the vertical plane. Only two fins, no cruciform interference.
- Fineness ratio 12 finned models were tested only to alpha = 7 deg (balance limit; P text), all others to 10 deg.

## Reference quantities
- Reference area S = frontal area of the body = pi/4 x 1^2 = 0.7854 in^2 (P: "S frontal area of the body"). Reference length d = 1.000 in (maximum body diameter).
- Moment reference point: the BASE of the body (P: "pitching moment about the base of the body based on frontal area and maximum diameter"), x = 9 d (F9) or 12 d (F12) from the nose. c.p. in the report is in calibers measured FORWARD from the base; data.csv converts to calibers aft of the nose: Xcp_nose = L/d - c.p.(base).
- Normal force coefficient CN = N/(qS); Cm = M/(q S d); c.p. = Cm/CN (calibers forward of base) (D, checked against Fig. 6 and Fig. 7 values).
- Re based on body length: 16.8e6 (F9, L = 9 in) and 22.3e6 (F12, L = 12 in) (P) = 1.87e6 and 1.86e6 per in (D) (about 22.4e6 per ft, 73e6 per m).
- Mach number 4.06 (P).
