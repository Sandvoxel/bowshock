# AGARD Calibration Model B (60 deg delta wing-body), NACA TN 3300 model

Source drawing: TN 3300 Fig. 1 (PDF p. 9). All lengths printed in inches on the drawing; d = body diameter = 0.8 in (printed ".8" at the base). Units of D below are my division by 0.8 in.
Everything below is PRINTED (drawing dimensions or text) unless marked [computed] (arithmetic on printed values) or [INFERENCE]. Nothing was scaled from the drawing.

## Body (axisymmetric, sharp nose tip)
- Diameter d = 0.8 in (1 D). Total length 6.8 in = 8.5 D (fineness 8.5, printed in text). Sting-supported, no model base boattail.
- Nose: length 2.40 in = 3.0 D (printed). Contour (printed eq. in Fig. 1): r = (x/3)[1 - (1/9)(x/d)^2 + (1/54)(x/d)^3], x measured from nose tip (same units as d). Check [computed]: r(3d)=d/2, dr/dx(3d)=0 (tangent to cylinder), r'(0)=1/3 (half-angle 18.4 deg).
- Cylindrical afterbody: 4.40 in = 5.5 D (6.8 - 2.40) [computed]. Base plane flat at x = 6.8 in = 8.5 D; base is an annulus (sting windshield exits the base, see below).

## Delta wing (all dims printed in Fig. 1 unless marked)
- Planform: 60 deg delta, leading-edge sweep 60 deg measured from the lateral (span) axis, i.e. 30 deg half-apex angle; straight trailing edge perpendicular to axis (zero TE sweep), zero tip chord (pointed delta).
- Span b = 3.2 in = 4.0 D (printed; text: "span four times body diameter").
- Wing apex (virtual, inside body) at x = 2.40 + 0.507 = 2.907 in = 3.634 D from nose tip [computed from printed 2.40 and .507].
- Root chord on centreline c_r (apex to trailing edge) = 2.771 in = 3.464 D (printed 2.771; check 1.6/tan30 = 2.771 [computed]).
- Wing trailing edge at x = 2.907 + 2.771 = 5.678 in = 7.098 D from nose; TE is 1.122 in = 1.40 D forward of body base (printed 1.122).
- LE meets body surface at x = 2.40 + 1.200 = 3.600 in = 4.5 D (printed 1.200). Exposed root chord (at body surface) 2.078 in = 2.60 D (printed 2.078). Exposed semi-span 1.2 in = 1.5 D [computed 1.6 - 0.4].
- Tip chord = 0 (pointed). Taper ratio 0. Fin count: 1 wing (2 panels), horizontal; no tail surfaces, no control surfaces.
- Section: symmetric circular-arc, thickness ratio t/c = 0.04 based on the STREAMWISE chord (text). Max thickness at root = 0.04 x 2.771 = 0.111 in = 0.139 D [computed]. LE and TE thickness = 0 (sharp) [INFERENCE: full circular arc has zero thickness at both ends; the report does not print an LE radius]. Spanwise variation of thickness (constant t/c streamwise vs constant absolute) is not stated in the report.
- Wing incidence / dihedral: none.

## Reference quantities used BY THE REPORT
- Coefficients are based on TOTAL WING AREA S = 0.5 x 3.2 x 2.771 = 4.434 in^2 = 6.928 D^2 [computed from printed dims; report does not print the number] (includes the part inside the body).
- Pitching-moment reference length: mean aerodynamic chord c_bar = 2/3 x root chord = 1.847 in = 2.309 D [computed; text defines c_bar as two-thirds root chord].
- Moment reference point (printed in text and marked in Fig. 5): on the body axis 2/3 root chord aft of the wing apex = 2.907 + 1.847 = 4.754 in = 5.943 D from nose tip [computed]. The marker in Fig. 5 reads ~5.95-5.96 D (read from plot, +-0.02), consistent.
- Pitching moment sign: positive nose-up (Cm_alpha > 0 and x_cp forward of the reference point, i.e. unstable).

## Reference quantities used IN data.csv (converted, state in each row)
- Sref(body) = pi d^2/4 = 0.5027 in^2 [computed]. S_wing/Sref = 8.820 [computed].
- Force/moment coefficients in data.csv are given on Sref(body) and d (CN, CD, CNa, CD0) and Cm on Sref(body)*d: Cm_body = Cm_report x (S c_bar)/(Sref d) = 20.37 x Cm_report. Raw report-basis values are quoted in each row's notes. To get the report basis divide by 8.820 (forces) or 20.37 (Cm).
- Moment reference point for Cm rows: 5.943 D from nose (unchanged).
- Xcp is reference-independent: calibers (D = 0.8 in) from nose tip, positive aft.

## Protuberances / appendages / test hardware
- Boundary-layer trip strips (fixed-transition runs only): strips 3/16 in wide, ~0.02 in thick (text), on nose at ~0.5 in aft of tip (drawing dimension ".5") and on the wing panels at 0.25 in from the leading edge (drawing dimension ".25") [INFERENCE: ".5"/".25" locate the strip bands; exact strip edge not stated]. Clean runs: no strips (natural transition).
- Sting windshield (force tests): straight portion 1.6 in = 2.0 D long (printed 1.6; text "about 2 body diameters"), diameter 0.4 in = 0.5 D (printed .4), followed by a conical flare back to the balance sting (Fig. 1). Windshield/base diameter ratio 0.5 "conforms to AGARD specs, although known to border on the critical".
- Four pressure probes in the base annulus (Figs. 2b, 2c) to sense annulus pressure for the zero-base-drag correction.
- Base-pressure tests: hollow vented cylindrical sting, sting diameter/model diameter = 0.375 (0.3 in); constant-diameter sting length behind base = 3.6 D.
