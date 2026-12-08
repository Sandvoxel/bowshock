# Slender finned body with 30-deg and 40-deg (total-angle) conical noses (NACA RM L54A27)

Source: Piland and Putland, NACA RM L54A27 (1954), Fig. 1 (PDF p.8), Table I (PDF p.7), text (printed pp.2-3).
"P" = printed in the report; "S" = scaled from the (hand-lettered) sketch. Inches, model scale (1:1 as flown - the models are small free-flight models, not scaled dimensions).
Stations are measured from the apex (Sta 0) of the imaginary pointed forebody that the nose-1 sketch was drawn from, positive aft; all models share the body aft of Sta 1.53.

## Common body (P unless noted)
* Body of revolution, maximum diameter 1.00 in (P "1 dia", radius 0.500 from Sta 4.50 to Sta 13.00 per Table I). Overall length to the base: Sta 15.00 (P). Ordinates aft of Sta 1.53 (Table I, models 1, 2, 4-7):

| Sta | 1.530 | 1.722 | 2.095 | 2.469 | 4.157 | 4.500 | 13.00 | 15.00 |
|---|---|---|---|---|---|---|---|---|
| radius | 0.300 | 0.324 | 0.363 | 0.391 | 0.494 | 0.500 | 0.500 | 0.360 |

  Between tabulated stations the contour is smooth (ogive-type blend from Sta 1.53 to 4.50, S); the cylinder runs Sta 4.50 to 13.00; boat-tail from Sta 13.00 to 15.00 (radius 0.500 to 0.360; straight cone assumed between the two tabulated points, half-angle 4.0 deg, S).
* Base: flat, 0.72 in dia (P ".72 dia", radius 0.360 at Sta 15.00); base area / Sref = 0.518. 24S-T aluminium-alloy base plug, no nozzle or sting (free flight, no jet). Base is plain and flat (no tail nut).
* Construction: mahogany, finished smoothly with clear lacquer (P); fin material not stated.
* Reference: Sref = pi/4 * 1.00^2 = 0.7854 in2 (P: "maximum frontal area"); reference length (not used for drag) = 1.00 in diameter.
* Body (model-scale) length for Reynolds number: not stated numerically; body length about 15 in = 1.25 ft is consistent with the stated Re range (6e6 at M 0.7 corresponds to standard sea-level Re/ft x 1.25 ft). Cone models are slightly shorter than the 15 in station length (the tips begin at Sta 0.41 and 0.706) - Re is on "body length" as the report states.

## Nose shapes (all with their joint to the common body at Sta 1.53, radius 0.300, P)

| model | nose | key dimensions | tip station | in data.csv |
|---|---|---|---|---|
| **4** | **cone, 30 deg total angle (15 deg half angle)** | P: 15 deg, length 1.12 (so base radius 1.12 tan 15 = 0.300 checks); sharp tip | Sta 0.41 (S) | yes |
| **5** | **cone, 40 deg total angle (20 deg half angle)** | P: 20 deg, length 0.824 (0.824 tan 20 = 0.300 checks); sharp tip | Sta 0.706 (S) | yes |
| 1 | spherical segment (reference) | P: sphere radius 0.322 centred at Sta 1.647; meets the body at Sta 1.53, radius 0.300 (consistent: sqrt(0.322^2-0.117^2) = 0.300); dimension 1.647 printed | Sta 1.325 (computed) | yes (reference) |
| 2 | flat face, sharp shoulder | P: 0.6 dia face at Sta 1.53, body as model 1 | Sta 1.53 | yes (not a cone) |
| 3 | flat face with rounded shoulder | P: 0.6 dia face at Sta 1.53; shoulder radius 0.42; contour (Sta, radius): 1.530/0.300, 1.824/0.420, 4.157/0.494, 4.500/0.500, 13.00/0.500, 15.00/0.360 (Table I, right) | Sta 1.53 | yes (not a cone) |
| 6 | model 1 + thin spike | P: spike dia 0.02, length 2.00 ahead of Sta 1.53 | - | not digitised |
| 7 | model 1 + thicker spike | P: spike dia 0.09, length 1.15 ahead of Sta 1.53 | - | not digitised |

Nose junction: cone half-angle 15 deg / 20 deg changes to about 7 deg (ordinates 0.300 at Sta 1.53 to 0.324 at 1.722) aft of Sta 1.53 - i.e. a small angle break at the cone base, no separate shoulder or cylinder.

## Fins (three, equally spaced - 120 deg; P text/Fig. 1 end view)
| parameter | value | P/S |
|---|---|---|
| count / spacing | 3, 120 deg (one fin straight up in Fig. 1 end view) | P |
| root leading edge station | Sta 12.30 | P |
| root trailing edge station | about Sta 14.1 (12.30 + 1.8; scaled 14.0) - i.e. NOT at the base plane (base at Sta 15.00); TE of tip reaches about Sta 15.8, 0.8 in behind the base | S |
| planform | untapered swept parallelogram (LE and TE parallel) | S (sketch) |
| chord (streamwise, constant) | 1.8 in (Section A-A chord printed 1.8; sketch gives 1.70 root, 1.77 tip) | P / S |
| tip radius (span from the body axis) | 2.30 in (P "2.30 rad."); exposed semispan = 2.30 - 0.50 = 1.80 in | P |
| LE sweep | about 44-45 deg (tip LE about Sta 14.04 vs root LE 12.30 over 1.80 span) | S |
| exposed area per fin | about 1.8 x 1.8 = 3.2 in2; exposed aspect ratio per panel about 1.0 | S |
| section (A-A) | hexagonal / double-wedge with flat middle: chord 1.8 = 0.6 forward wedge + 0.6 flat + 0.6 aft wedge; maximum thickness 0.05 (t/c = 2.8 %); "not to scale" in the sketch; edges sharp (LE wedge half-angle about 2.4 deg, S) | P |
| fin station vs body | fins attach on the cylindrical part and boat-tail region (Sta 12.30-14.1); fin root chord straddles the start of the boat-tail (Sta 13.00) | S |

## Reference conditions for data.csv
* CD = total drag coefficient from deceleration: CD = -(W/(q S g)) (a + g sin(gamma)) (P, text p.2) with S = maximum frontal area 0.7854 in2; base drag included (flat 0.72 in dia base, no jet).
* Free flight, helium-gun launch, coasting (no motor) - the whole flight is power-off. alpha ~ 0 (no angle of attack data).
* Reynolds number on body length: Fig. 3 gives a straight line 5.8e6 (M 0.7) - 11.2e6 (M 1.3) (text: 6e6 and 11e6).
