# AGARD Calibration Model B (60 deg delta wing-body), 115.8 mm Boeing model used in VTI T-38 / NAE 5 ft / T-35 tests

Primary drawing: Damljanovic, Vitic, Vukovic 2006 (Sci.-Tech. Review 56(2)), Fig. 1 (basic dimensions), Fig. 2 (sting), Fig. 3 (sting/balance/model relation), Table 1 (PDF pp. 2-3 = printed pp. 53-54).
All numbers below are PRINTED on those figures/tables unless marked [computed] (arithmetic on printed values) or [INFERENCE]. Nothing was scaled from a drawing. D = body diameter = 115.798 mm (printed on Fig. 1/3).

## Body (axisymmetric, sharp nose tip)
- Diameter D = 115.798 mm (Table 1 rounds to 0.1158 m). Total length L = 8.5 D = 984.28 mm (printed Fig. 3; Table 1: 0.9843 m). Flat base at x = 8.5 D; model is hollow at the rear (balance adapter inside; sting passes into the base cavity).
- Nose: length 3 D = 347.39 mm (printed Fig. 1/3). Ogive contour with tip half-angle 18.43 deg (printed Fig. 1; tan 18.43 deg = 1/3 [computed]). The VTI paper prints only the symbol "r" for the ogive radius, not the equation. The AGARD-B specification (reproduced in NACA TN 3300, Fig. 1/eq. 1) gives r = (x/3)[1 - (1/9)(x/D)^2 + (1/54)(x/D)^3] with x measured from the tip in units of D; check [computed]: r(3D)=D/2, dr/dx(3D)=0, r'(0)=1/3 (=18.43 deg), consistent with the printed tip angle. [Equation taken from the AGARD/TN 3300 definition, not from the VTI paper.]
- Cylindrical afterbody 5.5 D (8.5 D - 3 D) [computed].

## Delta wing (planar, no dihedral, no incidence; one wing = two panels)
- Planform: 60 deg delta (equilateral triangle: apex forward, straight trailing edge), leading-edge sweep 60 deg from the lateral axis = 30 deg half-apex angle (printed "60 deg" Fig. 1; text "delta in the form of an equilateral triangle").
- Span b = 4 D = 463.2 mm (printed Fig. 1; Table 1: 0.4632 m). Tip chord 0 (pointed delta), taper ratio 0, trailing-edge sweep 0 [computed from the triangle].
- Root chord on the centreline (apex to TE) c_r = 3.464 D = 401.1 mm (printed Fig. 1 "3.464D"; 2*sqrt(3) D).
- Wing apex (virtual, inside the body) at 3 D + 0.634 D = 3.634 D from the nose tip (printed "0.634D" measured from nose/cylinder junction at 3 D). TE at 3.634 + 3.464 = 7.098 D from nose = 1.402 D forward of the base (printed "1.402D").
- LE meets the body surface at 4.5 D from nose (printed 3 D + 1.5 D). Exposed root chord 2.598 D (printed "2.598D"). Exposed semi-span 1.5 D [computed 2 D - 0.5 D].
- Section: symmetric bi-convex circular arc, thickness 4 % of chord (text of Damljanovic 2021: "4% thick bi-convex"; NACA TN 3300 specifies 0.04 of the STREAMWISE chord). Maximum thickness at root ~ 0.04 x 3.464 D = 0.139 D [computed; assumes constant 4 % streamwise t/c across the span, spanwise variation not stated in the VTI papers]. LE and TE thickness 0 (sharp) [INFERENCE: full circular arc].
- Planform area (theoretical, includes the part inside the body) S_w = 0.5 x 4 D x 3.464 D = 6.928 D^2 = 0.0929 m^2 (printed Table 1: 0.0929 m^2 = Sref of the report).
- Mean aerodynamic chord c_bar = 2/3 c_r = 2.309 D = 0.2674 m (printed Table 1 "Lref 0.2674 m"; 0.2674/0.115798 = 2.309 [computed]).
- Wing span reference for lateral coefficients Bref = 0.4632 m (printed).

## Reference quantities used BY THE VTI REPORTS (wind-axis coefficients)
- Reference area S_ref = wing planform area 0.0929 m^2; moment reference length = c_bar 0.2674 m; moments reduced to the "a.c." at 50 % of c_bar.
- Moment reference point: 5.943 D from the nose (printed in Damljanovic 2021 Sec. 5.4; Damljanovic 2006 prints "2.557D upstream of the model base" on Fig. 3 and "1.155D upstream of the downstream edge of the wings"): 8.5 - 2.557 = 5.943 D [computed]; also 7.098 - 1.155 = 5.943 D [computed]; also nose-side check: MAC LE at 4.789 D + 0.5 x 2.309 D = 5.943 D [computed].
- Coefficients are wind-axis FOREBODY coefficients (axial force with the base-pressure contribution removed). Cx = drag, Cz = lift, Cm = pitching moment (positive nose-up inferred from sign of dCm/dalpha > 0 with xcp forward of the reference point), Cpb = base-pressure coefficient (p_b - p_inf)/q.
- Base area S_b = pi D^2/4 = 0.01053 m^2 (printed Table 1).
- Table 1 also prints "reference point position for moment calculation X_ref = 0.005 m" - this is the distance from the VTI40A balance centre to the reference point (balance centre is 5 mm upstream of the reference point, text), NOT a position on the model.

## Reference quantities used IN data.csv (converted)
- Force coefficients (CN, CNa, CD, CD0) are converted to S_ref = pi D^2/4 (body cross-section): value_body = value_wing x 8.8213 (= S_w / S_body = 6.9282/0.78540). This follows the convention used in the sibling TN 3300 folder. Published wing-area values are quoted in the notes of derived rows and can be recovered by dividing by 8.8213.
- Cm in data.csv: Cm_body = Cm_published x (S_w c_bar)/(S_body D) = x 20.371 (reference S_body and D, moment about 5.943 D, nose-up positive). Published value in notes.
- Xcp is reference independent: calibers (D) from nose tip, aft positive.

## Sting / balance / test hardware (affects base flow)
- Tail sting diameter 57.9 mm = 0.5 D (printed); straight part 702.3 mm = 6.06 D [computed] (of which 602.96 mm = 5.2 D behind the model base, printed); conical transition to the support with 7.9 deg included angle (printed; AGARD specification "10 deg max"); sting overall length 1345.1 mm (Fig. 2).
- Balance: VTI40A six-component internal balance (2006 test); Able Mk XVIII 2.0 in balance (1986 test); balance centre 5 mm ahead of the moment reference point.
- Base pressure: ONE orifice at the end of a tube routed through the balance adapter, sensing the cavity pressure around the sting at the base (single point).
- Boundary-layer trips / protuberances: none described; natural (uncontrolled) transition (Damljanovic 2021 Sec. 2).
- Model supplier: Boeing (same physical model tested in NAE 5 ft 1981, T-38 1986/2006). Other VTI sizes: D = 178 mm (made by VTI, T-35 only), 35 mm, 20.3 mm; frontal blockages (zero incidence): T-38 0.53 % (115.8 mm), 1.25 % (178 mm); T-35 0.10 % (115.8 mm), 0.24 % (178 mm) (EUCASS 2015 Table 1).
- AEDC 4T reference model: 0.15 % blockage in the AEDC 4T (diameter not given in the papers used).
