# NACA RM-10 research body, four 60-deg swept fins (NACA TN 3320)

Source: Jackson, Rumsey, Chauvin, NACA TN 3320 (1954), Fig. 1 (PDF p.13), Figs. 5-6 (PDF p.17-18), text pp.3-4.
"P" = number printed in the report; "S" = scaled/derived from the drawing or from printed numbers.
All lengths in inches unless noted. Station (Sta) is measured from the nose tip (Sta 0), positive aft.

## Two scales were flown (both geometrically identical, half-scale = 0.5 x every dimension)

| item | full scale (data.csv default) | half scale (rows labelled HALF-scale) |
|---|---|---|
| body length | 146.5 in = 12.2 ft (P: 12.2 ft; Sta 146.5 P) | 73.25 in = 6.1 ft (P: 6.1 ft) |
| max diameter | 12.00 (P: Y_max = 6.0) | 6.00 (P: Y_max=3.0 in profile eq.) |
| reference area S | 0.785 ft2 (P) = 113.1 in2 = pi/4 * 12.0^2 | 0.196 ft2 (P) |
| Reynolds-number length | 12.2 ft (P) | 6.1 ft (P) |
| base diameter | 7.272 (P, Fig. 5) | 3.636 (P, Fig. 6 "3.636D" is the half-scale base dia.) |
| base area / S | 0.367 (P, text p.5) | 0.367 |

## Body of revolution (nose + body + afterbody are ONE continuous parabolic arc)

* Profile (P, Fig. 1): full scale Y = 6.000 - 0.0007407 X^2, where X is measured from the station of maximum diameter (Sta 90, X positive aft, negative forward); half scale Y = 3.000 - 0.0014814 X^2 about Sta 45. Y = radius.
* Basic parabola has fineness ratio 15 (length 180 in, pointed stern at Sta 180); cut off at 81.25 % of length (Sta 146.5) to make room for the rocket jet, leaving actual fineness ratio 12.2 (P, text p.3).
* Nose: sharp-tip paraboloid, NO separate nose cone. Tip at Sta 0 (Y=0.000); dY/dX at the tip gives a 7.6-deg half-angle (computed from the profile equation). No blunting is stated.
* No cylindrical section: maximum radius 6.000 occurs only at Sta 90 (61 % of length). No boat-tail as such - the aft part of the same parabola closes to the base.
* Computed ordinates (radius from the printed equation, full scale): Sta 10: 1.260; 20: 2.371; 30: 3.333; 40: 4.148; 50: 4.815; 60: 5.333; 70: 5.704; 80: 5.926; 90: 6.000; 100: 5.926; 110: 5.704; 120: 5.333; 130: 4.815; 140: 4.148; 146.5: 3.636 (P).
* Construction: spun magnesium-alloy skin; cast magnesium-alloy tail cone carrying the fins (P). Body coordinates within 0.020 in of design, surfaces "smooth and highly polished" at launch (P).

## Base

* Flat annular base plane at Sta 146.5, outer diameter 7.272 (P, Fig. 5). Skin thickness at the rim 0.10 (P label ".10") and annular rim width 0.511 (P label ".511"; interpretation from drawing).
* Sustainer rocket-motor nozzle (exit diameter 6.25 P "6.25 D", throat 2.426 P "2.426 D", ~30 deg conical exit, S) sits inside the base opening; 16 bleed holes of 1/2 in diameter around the nozzle (P "1/2 D 16 Bleed holes"); a 1/4 in dimension at the base rim is drawn (meaning not stated; the nozzle exit appears slightly recessed from the base plane, S).
* Data are therefore for a BLUNT base with a (burnt-out, empty) nozzle cavity, base-drag coefficient referenced to the full 7.272 in base area (area ratio 0.367, P). Base pressure measured in the annular cavity between nozzle and skin, sealed from the forebody (P).
* Half-scale models (Fig. 6): base dia 3.636 P, nozzle exit 3.015 P ("3.015 D"), models A,B,C,E have a 9-deg straight-cone nozzle exit (9 deg P) and model D a 30-deg exit (30 deg P, throat 1.50 P / 1.755 P) - internal base configuration differs between half- and full-scale (report states this as a possible cause of the base-drag difference).
* NO tail nut, sting or other protuberance: free-flight models, no launch lugs/rails are shown or stated.

## Fins (four, cruciform, equally spaced, "+" orientation seen in Fig. 1 end view)

| parameter | value | printed / scaled |
|---|---|---|
| count | 4 at 90 deg | P (text p.3) |
| tip-to-tip span (opposite fin tips, across the body) | 35.88 in (semispan from axis 17.94) | P (Fig. 1 end-view dimension "35.88") |
| exposed semispan, root at body surface | 17.94 - local body radius (4.87 at Sta 129 on the LE root, 3.636 at base) = about 13.1 (LE root) to 14.3 (base) | S |
| plan form | untapered (parallelogram), TE parallel to LE | P (text) |
| LE sweep | 60 deg (from the lateral/ span line) | P (Fig. 1) |
| fin root LE station | Sta 129 | P (Fig. 1) |
| streamwise chord (constant) | about 17.5 in (root TE reaches the base, Sta 146.5) from the drawing; 18.14 in follows if the printed 9.07 in normal-to-LE chord and 5 % streamwise t/c are taken at face value. The two are 3.5 % apart; the printed total aspect ratio 2.04 with b = 35.88 favours 17.5 (b^2/AR = 631 in2 = 35.88 x 17.6). | S / P |
| chord normal to LE | 9.07 in (P, Fig. 1 label); 8.75 in if the chord is 17.5 | P |
| tip LE station | about Sta 151.6 (Sta 129 + (17.94-4.87) tan 60); the fin tips trail well behind the base plane (tip TE about Sta 169) | S |
| total aspect ratio | 2.04 (P, text p.4) - defined on a plan area spanning the body (b x chord) | P |
| section | symmetric circular-arc (biconvex) profile, 10 % thick normal to the leading edge; 5 % thick in the streamwise direction (about 0.88-0.91 in max thickness); sharp LE and TE | P (text p.4, Fig. 1 label "Circular-arc profile t/c = 0.10") |
| surface | not stated for the fins (body is stated polished) | - |

Fin LE/TE thickness: zero (circular-arc section) - no blunt edges stated. Fin root is attached to the cast tail cone; fillet/fairing none shown. Fin position: leading edge root at 129.0/146.5 = 88 % of body length, fins entirely aft; root TE at the base plane.

## Reference conditions for data.csv

* Coefficients: total drag coefficient CDT = D/(q S), S = maximum body frontal area (0.785 ft2 full scale; 0.196 ft2 half scale); base drag IS included (flat base, 7.272 in dia, with the open nozzle). Zero-lift (alpha = 0 assumed; flight is a ballistic decelerating trajectory so alpha is small but not measured/tabulated).
* Reynolds number on body length (12.2 ft full / 6.1 ft half scale).
* No moment reference length is needed (only CD0 is tabulated); moment reference would be body diameter 12.0 in / length 146.5 in.
