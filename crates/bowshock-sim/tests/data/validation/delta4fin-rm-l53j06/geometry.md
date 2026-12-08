# Geometry: NACA RM L53J06 "wingless fin-controlled missile" model (body of revolution + 4 cruciform 60-deg delta fins at the base)

Source: Burrows & Newman, NACA RM L53J06, Fig. 2(a) (complete model, PDF p.17) and Fig. 2(b) (fin details, PDF p.18), plus text p.4 (PDF p.6).
All linear dimensions in inches (model scale, as tested; model = the full-size tunnel model, 5-in diameter).
"PRINTED" = number printed on the drawing or in the text. "DERIVED" = computed from printed numbers. "READ" = scaled from the drawing (pixel measurement on a 4x render; about +-0.03 in).

## Reference quantities
- Reference diameter d = 5.000 in (PRINTED). Reference length for Cm = d. (Text: "maximum diameter of missile body, 1 caliber".)
- Reference area A = maximum body cross-section = pi/4 * 5.000^2 = 19.635 in^2 (DERIVED; text defines A as "maximum cross-sectional area of missile body"). All forces (CN, CA, CL, CD) use q*A; moments use q*A*d.
- Moment reference point (pitching moment axis = balance electrical axis): 30.774 in from the nose = 6.155 cal (PRINTED 30.774 in on Fig. 2a; text p.7 says "6.15 calibers from the model nose"). Cm positive nose-up; CN positive normal to the axis in the pitch plane (Fig. 1).
- Fineness ratio 8.45 (PRINTED, text p.4): L/d = 42.234/5.000 = 8.447.

## Body (smooth aluminium, assembled from conical sections, text p.4)
Station x from nose tip, diameter D:
| segment | x start (in) | x end (in) | D start (in) | D end (in) | basis |
|---|---|---|---|---|---|
| tip cone (31.5 deg INCLUDED angle) | 0 | 3.032 | 0 | 1.709 | PRINTED 31.5 deg, 3.032, 1.709 (check: half-angle atan(0.8545/3.032)=15.7 deg) |
| second cone | 3.032 | 13.171 | 1.709 | 4.825 | PRINTED 13.171, 4.825 (half-angle 8.7 deg DERIVED) |
| short blend/flare to max diameter | 13.171 | 15.319 | 4.825 | 5.000 | PRINTED 15.319, 5.000 (shape between read as straight) |
| long slightly tapering section | 15.319 | 29.894 | 5.000 | 4.496 | PRINTED 5.000 at 15.319, 4.496 and 29.894; taper confirmed by pixel scan of the outline (D=5.01 at x=16, 4.77 at 22, 4.56 at 28, 4.50 at 29.5; half-angle ~1.0 deg). |
| boattail (4.5 deg half-angle) | 29.894 | 42.234 | 4.496 | 2.553 | PRINTED 4.5 deg, 29.894, 42.234, 4.496, 2.553 (check: 4.496 - 2*12.34*tan4.5deg = 2.553; consistent) |
- Nose tip: pointed (sharp) tip cone; the nose is a two-cone (stepped-angle) shape, NOT an ogive. Text calls it "31.5 deg nose section".
- Total length 42.234 in (PRINTED). Base diameter 2.553 in (PRINTED); base area 5.12 in^2 = 0.26 of A, open base (sting enters the base; sting diameter not given; tested with three sting sizes for tare on body-alone only).
- No other protuberances (no launch lugs, no fairings). Fin pivot shafts are internal; a 0.021-in clearance around each pivot shaft allows leakage between inside of the model and outside (sealed for the body-alone tests). A 0.026-in gap between body and fins at zero deflection.

## Fins (4, cruciform "+", all at the base; two diametrically opposed (aluminium) fixed at 0 deg, other pair (steel) movable in pitch/roll)
- Planform: triangular (delta) with pointed tip (tip chord ~0): leading-edge sweep 60 deg measured from the normal to the body axis (PRINTED 60 deg on Fig. 2b: the LE makes 60 deg with the line perpendicular to the body axis; check: root chord 6.171 over the 3.56-in rise of the LE above the body at the LE root gives atan(6.171/3.56)=60.0 deg); trailing edge perpendicular to the axis; the tip is at the trailing edge.
- Root chord (along body) c_r = 6.171 in (PRINTED). Exposed semi-span 4.048 in (PRINTED, measured at the TE from the body surface). Tip-to-tip span of a fin pair including the body base: 10.649 in (PRINTED) = 2*4.048 + 2.553 (DERIVED, consistent). Exposed area of one fin 12.5 in^2 (PRINTED; = 0.5*6.171*4.048 = 12.49). So AR_exposed = b_exp^2/S = 4.048^2/12.5 = 1.31 per fin panel (DERIVED), taper ratio 0.
- Mean aerodynamic chord of exposed fin 4.108 in (PRINTED; = 2/3 c_r = 4.114). Hinge axis at 0.685 c (PRINTED label "0.685c" on the fin drawing); hinge axis is 2.344 in forward of the trailing edge at the root (PRINTED 2.021 + 0.323 in, Fig. 2a) i.e. x = 40.213 in from nose (DERIVED from 2.021 in forward of the base plane).
- Fin position: trailing edge of root chord at x = 42.234 + 0.323 = 42.557 in (the fin TE is 0.323 in aft of the base plane, PRINTED 0.323 on Fig. 2a, small arrow; interpretation as base-to-TE distance is READ), so root LE at x = 36.386 in (DERIVED: 42.557 - 6.171; the drawing pixel scan gives 36.3 in). The fins therefore sit on the boattail (4.5-deg surface) with the TE at the base plane.
- Section: double wedge (sharp, flat-sided wedges forward and aft of the maximum-thickness line), maximum thickness at 70 percent chord (PRINTED, text p.4; Fig. 2b section C-C shows 4.064 in from LE of a 6.191-in section chord = 65.6 percent: the 6.191 is the length of the chord in the section plane; 70 percent in the text). Wedge included angles 4 deg 10 min (forward) and 8 deg 18 min (aft) (PRINTED on section C-C). Maximum thickness 0.296 in (PRINTED, section B-B; DERIVED check 4.064*tan(4.167 deg)=0.296) => t/c = 0.296/6.19 = 4.8 percent (DERIVED). Leading-edge thickness 0.009 in, trailing-edge thickness 0.012 in (PRINTED, sharp-ish LE, blunt TE of 0.012 in).
- Fin surface condition for the stability tests: 1/4-in band of 0.010-0.012-in carborundum on both surfaces near the leading edge (transition fixed); body smooth (text p.7, tests with fully rough body and fins gave the same results, Figs. 5 and 6).
- Fin deflection angles: horizontal pair dH = 0, -2, -4, -6 deg (pitch), vertical pair dV = 0, +-2, +-4, +-6 deg (roll). Only the dH = dV = 0, beta = 0 data are digitised in data.csv.

## Configurations in data.csv
1. `config=finned` : body + 4 fins, dH = dV = 0, beta = 0 (CNa, neutral point, CD0, CN/Cm/CD/Xcp vs alpha at M=0.50 and 0.88).
2. `config=body alone` : same body, all fins removed (CNa, CD0/CA, Cm at alpha=4).
Note on interpretation: this is a missile-type wind-tunnel model with FIN-STABILISED base-mounted delta fins on a boattail; the fin root chord region lies entirely on the 4.5-deg boattail (diameter at fin LE root ~3.4 in, at TE 2.55 in). Fin semi-span / body-radius at the TE is large (4.048/1.277 = 3.2).
