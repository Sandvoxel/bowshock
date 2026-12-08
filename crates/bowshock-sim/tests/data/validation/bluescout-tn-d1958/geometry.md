# Blue Scout 609A, 1/15-scale wind-tunnel model (NASA TN D-1958) - geometry

All lengths are MODEL inches (1/15 scale), measured from the *theoretical nose-cone apex* (the apex of the 22 deg cone extended through the blunted tip), unless noted.
Source: Fig. 1(a) (basic configuration G; pdf p.11, printed p.9) and Fig. 1(b) (configuration matrix; pdf p.12, printed p.10), plus text p.3-4. Fig. 1 is printed rotated 90 deg on the page.
Legend: **P** = dimension printed on the drawing / in the text; **S** = scaled by me from the drawing (pixel measurement); **I** = my inference (flagged).

## Reference quantities (P, text "SYMBOLS", pdf p.4)
- Reference area S = 0.0388 ft^2 (= maximum cylindrical cross-section; pi/4*2.668^2 = 5.59 in^2 = 0.03883 ft^2).
- Reference length d = 2.668 in (maximum cylindrical diameter, first-stage cylinder; printed as 2.67 on Fig. 1).
- Overall length l = 57.72 in (apex to fin trailing edge) = 21.634 d. Used for xcp/l in Figs 7, 8. Actual physical length (blunt tip to fin TE) = 57.72 - 0.76 = 56.96 in (I).
- Moment reference point: 38.29 in from apex (P; Fig. 1a) = 66.3 % of l (P, text) = 14.35 d.
- Full-scale ratio 1/15 (P).

## Body (axisymmetric)
| Item | Dimension | Source |
|---|---|---|
| Nose | 22 deg half-angle cone (label "22 deg" on drawing; consistent: 2.56*tan22 = 1.03 = 2.06/2), cone ends at x = 2.56 in | P (22 deg, 2.56) ; half-angle reading is my interpretation of the arc label (I) |
| Nose tip | spherical bluntness, r = 0.43 in; tip lies 0.76 in aft of the theoretical apex (dimension "0.76") | P |
| Forward cylinder | diameter 2.06 in, from x = 2.56 to x = 29.69 in (shoulder of cone and forward body are the same diameter) | P (2.06; 2.56; 29.69); scaled check: silhouette height 76 px vs 95.5 px for 2.67 in => ratio 0.80 (printed ratio 0.77) (S) |
| Transition (conical frustum) | 2.06 -> 2.67 in diameter between x = 29.69 and x = 32.90 in (length 3.21) | P (stations); diameter change S-confirmed |
| Main cylinder (first stage) | d = 2.67 in (2.668) from x = 32.90 to x = 54.76 in | P |
| Base flare (when fitted) | cone, half-angle delta_f = 13.5 deg (basic config) or 16.0 deg (configs C, F) ; length along axis 2.42 in (dimension "2.42", given for the 13.5 deg flare); radial rise at 13.5 deg = 2.42*tan13.5 = 0.58 in => base diameter ~3.83 in = 1.44 d (I; a label ".63" next to the fin-flare junction is probably the flare-lip radial dimension, not confirmed). 16 deg flare axial length not printed - likely same 2.42 in => base dia ~4.0 in (I) | P (13.5, 16.0, 2.42), rest I |
| Flare start / base station | flare starts at x = 54.76 in (end of 2.67 cylinder), flare base at ~57.18 in; fin trailing edge 0.47 in aft of the flare base (x = 57.72) | P (54.76, 2.42, 0.47, 57.72) |
| Without flare (A, D) | cylinder 2.668 in diameter ends at x ~ 54.76 in; fins (D) extend to x = 57.72, i.e. TE slightly aft of the first-stage base (text) | P (text p.3) |

## Fins (configs D-I): 4 cruciform, in-line with the pitch/yaw planes (+ orientation)
- Planform: delta (right-triangle) fin: root chord 2.40 in, exposed semispan 2.40 in (dimension "2.40" vertical), leading-edge sweep 45 deg (P: "leading-edge sweepback of 45 deg"; "2.40" horizontal projection), trailing edge perpendicular to the body axis (0 deg sweep) and tip chord ~0 (pointed tip) - read from the drawing (S/I). Text calls it a "delta planform fin".
- Exposed area per fin = 0.5*2.40*2.40 = 2.88 in^2 (derived). Exposed span / d = 0.90; root chord / d = 0.90.
- Position: TE at x = 57.72 in (21.63 d from apex), root LE at x ~ 55.32 in (20.73 d) (derived from 2.40 chord; drawing shows root LE at the flare start).
- Section: single-wedge, streamwise included angle 8 deg (P). Leading edge blunted, radius 0.017 in measured normal to the LE (P). Per drawing the end view shows the wedge thickening towards the TE/root: blunt trailing edge of thickness ~ chord*2tan4deg = 0.14*local chord => ~0.34 in at root TE (I - not printed; consistent with the large fin base contribution CA,b of fin-on configurations).
- With flare on (E, F, G, H, I): the flare cone encloses the inner part of the fin root; "about 33 % of total fin area is covered by flare and its wake" for the 13.5 deg flare (P, text p.6). Fins are not tapered into the flare; they protrude through it.
- Tip controls (config H only): 4 fin-tip controls deflected delta_t = 10 deg (geometry of the tip controls not given in the portions read).

## Protuberances (configs G, H, I) - printed dims, mapping of numbers to features is my reading of Fig. 1(a)
- Flat-plate antennas near the forward end (stations ~7.3-8.9 in from apex; section A-A): vertical pair: plan dims .27 and .70 in, thickness 0.05 in, 30 deg wedge LE; horizontal pair: .13 and .34 in, thickness 0.03 in, 30 deg LE. Treated by the authors as "small low-aspect-ratio canard surfaces".
- Wiring conduits (two, half-round, section B-B: r = 0.20 in and 0.12 in, at 45 deg to the pitch plane) from ~8.9 in to the launch fitting; dimensions 16.72 / 16.82 / 29.69 in appear to be conduit break stations.
- Launch fitting: small raised pad at x = 32.90 in, 0.67 in long (printed ".67"), near the cylinder shoulder.
These protuberances are NOT on configs A-F.

## Configuration matrix (Fig. 1b, P)
| Cfg | Fins | Protuberances | flare delta_f (deg) | tip control delta_t |
|---|---|---|---|---|
| A | off | off | 0 (none) | 0 |
| B | off | off | 13.5 | 0 |
| C | off | off | 16.0 | 0 |
| D | on | off | 0 | 0 |
| E | on | off | 13.5 | 0 |
| F | on | off | 16.0 | 0 |
| G | on | on (antennas+conduits+launch fitting) | 13.5 | 0 | <- basic config
| H | on | on | 13.5 | 10 |
| I | on | antennas off only (conduits + launch fitting on) | 13.5 | 0 |

## Surface condition
Boundary-layer transition fixed with a 0.1 in wide band of No. 80 carborundum grains in plastic adhesive at 3.56 in aft of the nose-cone apex (P).
