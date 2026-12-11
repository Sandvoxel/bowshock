# Aero model specification: every term, its range, its source and its status

The inventory of `bowshock-sim`'s aerodynamics as it stands (HEAD of 11 Dec 2026), for the restructure onto one published backbone (Moore's
Aeroprediction code, AP98/AP02/AP09; reports in `docs/research/papers/index.tsv`). Equations and full citations are in
[aero-references.md](aero-references.md); this file is the map: what each term computes, over which Mach numbers, from which method, and how much
of it is Bowshock's own.

**Status**
* **P** published method applied as written, inside the range its source covers.
* **P+** published method used beyond its source's range or with a choice of ours inside it (stated in the row).
* **O** own construction: no published source; an engineering choice, a blend between two methods, or a reading of a figure.
* **F** fitted: a number set from measured data (named in the row).

The registry and the flights are the check of the whole; none of the rows below is to be adjusted because a configuration is off.

## Normal force and centre of pressure

| # | Term | Mach | Method (source) | Status |
|---|---|---|---|---|
| L1 | Nose, shoulder, boattail, flare: slender-body `CN_alpha = 2 (A_aft - A_fore)/A_ref`, CP at the volume centroid | all | Barrowman 1967; Niskanen eqs. 3.19-3.28 | P below ~1.2; **P+** supersonic (slender-body theory is Mach independent; the curved nose's own supersonic loading from Rep. 1328 eq. 14 was tried and rejected, changelog 32) |
| L2 | Supersonic boattail lift factor `K(M)/2` | > 1.4 | Moore & Hymer AP09 Fig. 5, read from the figure | P (figure reading O); Moore's subsonic/transonic branch not used (O choice) |
| L3 | Flare lift and CP | all | Army handbook eqs. 5-8, 5-9 (= slender body); its Mach 1.5-4 charts not applied | **P+** |
| L4 | Blunt tip sphere carries no lift | > 1.0, full at 1.4 | Newtonian (pressure through the sphere's centre) | P; the 1.0-1.4 ramp O |
| L5 | Lift the nose induces on the cylinder behind it | ≥ first Mach of the method (~1.05-1.5) | NACA Rep. 1328 eq. 19 carried down the tangent elements (Appendix C closed form for a cone) | P; held at its first value below its range (O) |
| L6 | Afterbody lift increment | ≤ 1.2 | Moore, *Approximate Methods for Weapon Aerodynamics* (Fig. 3, AP09) | P; decay length one calibre **F** (own fit of Moore's Fig. 4); blend to L5 over M/f_n 0.2-0.4 and Mach 1.0-1.4 **O** |
| L7 | Boundary-layer displacement lift `0.00015 (l/d)` per degree | all | Hoerner & Borst, *Fluid-Dynamic Lift* ch. XIX (low speed) | **P+** (applied at every Mach number: O) |
| L8 | Body lift at angle of attack (viscous crossflow) `eta Cd_n sin^2 alpha` | all | Allen & Perkins TR 1048; Jorgensen TN D-7228 / TR R-474 (digitised) | P |
| L9 | Fin `CN_alpha` | ≤ 0.9 | Diederich (DATCOM 4.1.3.2 form) | P |
| L10 | Fin `CN_alpha` | ≥ 1.05 | finite-span linear lifting-surface theory by Mach box (Rep. 1041, TN 2114; DATCOM 4.1.3.2 charts) | P |
| L11 | Fin `CN_alpha` bridge | 0.9-1.05 | quartic through both ends | **O** |
| L12 | Fin second-order lift of a blunt trailing edge `(K2/K1) t/c` | ≥ 1.5, ramp from 1.2 | Busemann second-order series | P; ramp O |
| L13 | Fin lift growth with angle of attack `(K3/K1) alpha^2`, stall at 20 deg | ≥ 1.5, ramp from 1.2 | Busemann third order (Barrowman App. A); stall Niskanen | P; ramp O |
| L14 | Body-fin interference `K_W(B)`, `K_B(W)` and the carried lift's station | ≤ 0.9 | slender body (Spreiter, Rep. 1307) with Chart 16 | P; below `beta A` 0.5 extrapolated **O** |
| L15 | Body-fin interference | ≥ 1.05 | Rep. 1307 slender body / planar charts 4(a), 4(b), 14 | P; the afterbody-length mix O |
| L16 | Fin CP | ≤ 0.9 | quarter chord of the MAC to 0.5, Niskanen transonic quintic | P (Niskanen) |
| L17 | Fin CP | ≥ 1.05 | chordwise loading of the Mach-box solution | P; 0.9-1.05 smootherstep O |
| L18 | Wing-tail vortex interference (fin sets in line) | all | Rep. 1307 vortex model, simplified (one vortex per panel, strip theory) | **P+** |
| L19 | Fin-fin interference, 5+ fins | all | Barrowman 1967 | P |
| L20 | Tube fins: ring-airfoil lift, Fleeman CP with low-AR bridge | all | Ribner 1947; Fleeman | P; bridge O |

## Drag

| # | Term | Mach | Method (source) | Status |
|---|---|---|---|---|
| D1 | Skin friction: laminar, turbulent, transition, roughness limit, compressibility | all | Schlichting; Hoerner ch. 2; Niskanen eqs. 3.77-3.84 | P |
| D2 | Body friction factor `1 + 1/(2 f_B)`; fin thickness factor `1 + 2 t/c`; fin friction on the MAC | all | Niskanen eq. 3.85 (Hoerner) | P; MAC as the fin length O |
| D3 | Nose pressure drag | < 0.8 | Niskanen eqs. 3.86-3.87 | P |
| D4 | Nose pressure drag (drag rise) | 0.8 to the theory | Stoney, NASA TR R-100 Fig. 12, digitised; scaled to other fineness by the theory value; onset shifted `0.05 (f - 3)/2` (Nelson & Stoney) | P (data); fineness scaling and the linear shift **O** |
| D5 | Cone pressure drag | supersonic | Taylor-Maccoll, exact | P |
| D6 | Ogive, von Karman, parabolic pressure drag | supersonic | second-order shock-expansion, Rep. 1328 | P |
| D7 | Blunt tip: area-weighted sharp + cap drag; cap Newtonian above Mach 1 | all | modified Newtonian (Anderson); the weighting | cap P; weighting **O** |
| D8 | Boattail pressure drag | ≥ 1.2 / < 0.8 | Stoney TR R-100 eq. 1 (Missile DATCOM) / Niskanen eq. 3.88; one afterbody as one cone | P; 0.8-1.2 blend and the chord cone **O** |
| D9 | Base drag (power off) | ≤ 0.9 | `0.040/sqrt(C_fB)` (Hoerner's law) | constant 0.040 **F** (mean of two finned bodies measured in free flight, Hart RM L52E06); law P |
| D10 | Base drag (power off) | ≥ 1.0 | Aeroprediction mean body-alone base pressure table | P; 0.9-1.0 rise form **O** |
| D11 | Base drag (power on) | ≥ 1.2 | modified Brazzel correlation (Moore, power-on base drag report) | P; exit conditions (M_j 2.5, gamma 1.2) and the subsonic half **O** |
| D12 | Fin leading-edge drag (blunt edges) | all | Niskanen eqs. 3.89-3.93 (Hoerner), normal-Mach form | P |
| D13 | Fin trailing-edge base drag (blunt edges) | all | Hoerner eq. 39 (subsonic), Love TN 3819 (supersonic) | P; 0.9-1.15 blend and the rounded edge at half **O** |
| D14 | Fin wave drag, wedge sections | > 1 (held at 1.15 below) | oblique shock + Prandtl-Meyer (shock-expansion) | P; beyond detachment **O** |
| D15 | Fin wave drag, other sections | > 1 | Ackeret linear theory; Hoerner K = 6.0 for airfoils | P; `beta` floor at Mach 1.15 **O** |
| D16 | Sweep relief of fin wave drag | ≥ 1.3 | `1 - exp(-(x/0.95)^1.5)` | **F** (fitted to Love, NACA Rep. 1238, 11 triangular wings) |
| D17 | Transonic rise of fin wave drag | 0.80-1.05 | smoothstep shape from NACA TN 3501 and the Arcas fin data; onset from Korn's relation | shape P (read by eye); onset constant **O** |
| D18 | Launch lug, rail buttons | all | Swamee-Jain bore flow; Gaudet & Winter RAE TM Aero 1538 (buttons) | P; lug ring factor 0.7 **O** |
| D19 | Open aft end (hollow skirt) | all | Hart RM L52E06 measured ratio 0.8 | **F** (one measured body pair) |
| D20 | Axial drag at angle of attack (1 to 1.3 at 17 deg, 0 at 90) | all | shape of Niskanen 3.4.7 | **O** |
| D21 | Thrust at altitude (exit-area pressure term) | all | `(p_ref - p_amb) A_e` | P; `p_ref` choice documented |

## Damping and roll

| # | Term | Mach | Method (source) | Status |
|---|---|---|---|---|
| R1 | Pitch damping, strip theory `sum CN_alpha_i (x_i - x_cg)^2` | all | Barrowman 1967; Mandell et al. 1973 | P |
| R2 | Body crossflow damping `eta Cd_n` at subcritical crossflow | all | Jorgensen TR R-474 | **P+** (cylinder in uniform crossflow applied to a rotating body: O) |
| R3 | Jet damping | all | Zipfel 2014 | P |
| R4 | Roll forcing and damping of canted fins | ≤ 0.9 / ≥ 1.05 | strip theory with Diederich slope / Mach-box of one panel | P |

## Counts (by the row's main status; 45 rows)

| Status | Rows |
|---|---|
| P (as written) | 34 |
| P+ (extended past its source, or with an own choice inside) | 5: L1, L3, L7, L18, R2 |
| O (own construction as the row's main content) | 3: L11, D7, D20 |
| F (fitted to measured data) | 3: D9, D16, D19 (and the decay length inside L6) |

Most P rows also carry an O piece: a blend at a Mach boundary (0.9-1.05, 1.0-1.4, 1.2-1.7), a hold below a method's range, or a reading of a
figure. Those are named in the rows and are the first thing a backbone with continuous Mach coverage replaces.

## Next step

Map each row to its AP98 / AP02 / AP09 counterpart (the section and equation of the report), mark where AP09 has a method and Bowshock has an O or F,
and where Bowshock's method is the more exact one (Taylor-Maccoll cones, the Mach-box lifting surface, Rep. 1328's shock-expansion noses: AP09 uses
the same or approximations of them). The backbone then replaces the O and F rows and the boundary blends first.
