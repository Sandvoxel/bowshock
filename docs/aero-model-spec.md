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
| L3 | Flare lift and CP | all | slender body to 1.0; exact Stone-Sims yawing cone on `(A_aft - A_fore)/A_ref` from 1.4, SBT frustum CP (Moore & Hymer NSWCDD/TR-00/009 eqs. 1-9; Sims NASA SP-3007) | P; 1.0-1.4 ramp O |
| L4b | Conical nose supersonic: exact Stone-Sims yawing cone ODE (`yawing_cone_cna`) | > 1.0, full at 1.4 | Stone 1948; Sims NASA SP-3007; NACA Rep. 1135 Chart 8 | P; ramp O |
| L4 | Blunt tip sphere carries no lift | > 1.0, full at 1.4 | Newtonian (pressure through the sphere's centre) | P; the 1.0-1.4 ramp O |
| L5 | Lift the nose induces on the cylinder behind it | ≥ first Mach of the method (~1.05-1.5) | NACA Rep. 1328 eq. 19 carried down the tangent elements (Appendix C closed form for a cone) | P; held at its first value below its range (O) |
| L6 | Afterbody lift increment and CP | ≤ 1.2 | Moore & Moore AP09 Figs. 3-4 (`afterbody_length_factor`, `afterbody_cp_fraction`, cut-invariant exponential decay) | P; blend to L5 over M/f_n 0.2-0.4 and Mach 1.0-1.4 **O** |
| L7 | Boundary-layer displacement lift `0.00015 (l/d)` per degree | all | Hoerner & Borst, *Fluid-Dynamic Lift* ch. XIX (low speed) | P; faded out over Mach 1.0-1.4 as AP09 has none supersonically (changelog 37) |
| L8 | Body lift at angle of attack (viscous crossflow) `eta Cd_n sin^2 alpha` | all | Allen & Perkins TR 1048; Jorgensen TN D-7228 / TR R-474 (digitised) | P |
| L9 | Fin `CN_alpha` | ≤ 0.9 | Diederich (DATCOM 4.1.3.2 form) | P |
| L10 | Fin `CN_alpha` | ≥ 1.2 | finite-span linear lifting-surface theory by Mach box (Rep. 1041, TN 2114; AP09 s. 2.3) | P |
| L11 | Fin `CN_alpha` bridge | 0.9-1.2 | C1 Hermite cubic from Diederich at 0.9 to 3D thin-wing theory at 1.2 (AP09 s. 2.3 band) | **O** |
| L12 | Fin second-order lift of a blunt trailing edge `(K2/K1) t/c` | ≥ 1.5, ramp from 1.2 | Busemann second-order series | P; ramp O |
| L13 | Fin lift growth with angle of attack `(K3/K1) alpha^2`, stall at 20 deg | ≥ 1.5, ramp from 1.2 | Busemann third order (Barrowman App. A); stall Niskanen | P; ramp O |
| L14 | Body-fin interference `K_W(B)`, `K_B(W)` and the carried lift's station | ≤ 0.9 | slender body (Spreiter, Rep. 1307) with Chart 16 | P; below `beta A` 0.5 extrapolated **O** |
| L15 | Body-fin interference | ≥ 1.2 | Rep. 1307 slender body / planar charts 4(a), 4(b), 14 | P; the afterbody-length mix and 0.9-1.2 smootherstep O |
| L16 | Fin CP | ≤ 0.9 | quarter chord of the MAC to 0.5, Niskanen transonic quintic | P (Niskanen) |
| L17 | Fin CP | ≥ 1.2 | chordwise loading of the Mach-box solution (AP09 s. 2.3) | P; 0.9-1.2 smootherstep O |
| L18 | Wing-tail vortex interference (fin sets in line) | all | Rep. 1307 vortex model, simplified (one vortex per panel, strip theory) | **P+** |
| L19 | Fin-fin interference, 5+ fins | all | Barrowman 1967 | P |
| L20 | Tube fins: ring-airfoil lift, Fleeman CP with low-AR bridge | all | Ribner 1947; Fleeman | P; bridge O |

## Drag

| # | Term | Mach | Method (source) | Status |
|---|---|---|---|---|
| D1 | Skin friction: laminar, turbulent, transition, roughness limit, compressibility | all | Schlichting; Hoerner ch. 2; Niskanen eqs. 3.77-3.84 | P |
| D2 | Body friction factor `1 + 1/(2 f_B)`; fin thickness factor `1 + 2 t/c`; fin friction on the MAC | all | Niskanen eq. 3.85 (Hoerner) | P; MAC as the fin length O |
| D3 | Nose pressure drag | < 0.8 | Niskanen eqs. 3.86-3.87 | P |
| D4 | Nose pressure drag (drag rise) | 0.8 to the theory | Stoney, NASA TR R-100 Fig. 12 (Config 59 parabola, Config 57 1/2 parabola), digitised; scaled to theory value (steep cones `m_t > 1.15` mapped onto `[max(0.8 sin^2 theta, ...), cd_t]`) | P (data); fineness scaling **O** |
| D5 | Cone pressure drag | supersonic | Taylor-Maccoll, exact | P |
| D6 | Ogive, von Karman, parabolic pressure drag | supersonic | second-order shock-expansion, Rep. 1328 | P |
| D7 | Blunt tip: area-weighted sharp + cap drag; cap Newtonian above Mach 1 | all | modified Newtonian (Anderson); the weighting | cap P; weighting **O** |
| D8 | Boattail pressure drag | ≥ 1.05 / < 0.95 | axisymmetric method of characteristics over the afterbody (Stoney TR R-100 eq. 1 where it does not apply) / Niskanen eq. 3.88; 0.95-1.05 transonic rise (AP81/AP93 ADA111765; Stoney Fig. 10) | P (exact inviscid, changelogs 35, 39) |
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
| D20 | Axial force at angle of attack (`CA(M, alpha) - CA0` quartic by lifting-surface count) | all | Moore & Hymer NSWCDD/TR-96/240 Tables 1, 3; AP09 s. 2.7 Fig. 11 | P (`CA(90 deg) = 0` for tail-first symmetry) |
| D21 | Thrust at altitude (exit-area pressure term) | all | `(p_ref - p_amb) A_e` | P; `p_ref` choice documented |

## Damping and roll

| # | Term | Mach | Method (source) | Status |
|---|---|---|---|---|
| R1 | Pitch damping, strip theory `sum CN_alpha_i (x_i - x_cg)^2` | all | Barrowman 1967; Mandell et al. 1973 | P |
| R2 | Body crossflow damping `eta Cd_n` at subcritical crossflow | all | Jorgensen TR R-474 | **P+** (cylinder in uniform crossflow applied to a rotating body: O) |
| R3 | Jet damping | all | Zipfel 2014 | P |
| R4 | Roll forcing and damping of canted fins | ≤ 0.9 / ≥ 1.2 | strip theory with Diederich slope / antisymmetric full-span Mach-box (`b + 2R`, AP09 s. 2.3, 2.5 eq. 8, 2.9) + Busemann blunt-TE lift | P |

## Counts (by the row's main status; 45 rows)

| Status | Rows |
|---|---|
| P (as written) | 36 |
| P+ (extended past its source, or with an own choice inside) | 4: L1, L7, L18, R2 |
| O (own construction as the row's main content) | 2: L11, D7 |
| F (fitted to measured data) | 3: D9, D16, D19 |

Most P rows also carry an O piece: a blend at a Mach boundary (0.9-1.05, 1.0-1.4, 1.2-1.7), a hold below a method's range, or a reading of a
figure. Those are named in the rows and are the first thing a backbone with continuous Mach coverage replaces.

## Mapping onto the Aeroprediction code

The AP code's method per component and Mach band is AP93's Tables 6-8 (NSWCDD/TR-92/91, ADA266015, pp. 3-3 to 3-5; bands: subsonic < 0.8,
transonic 0.8-1.2, low supersonic 1.2-2.4, high supersonic 2.4-6, hypersonic > 6); AP95, AP98, AP02, AP05 and AP09 revise pieces of it (AP09:
body lift below and above Mach 1.2 with afterbody and boattail, boundary-layer displacement on long boattails, axial force at angle of attack,
nonlinear damping). AP05 is not in the collection (not on archive.org). "Same" means the same method or the same family at equal or higher fidelity.

| # | Bowshock | AP (report, section) | Relation | Action |
|---|---|---|---|---|
| L1 | slender body nose lift, all Mach | subsonic empirical; transonic semiempirical from Euler solutions; 1.2-2.4 Tsien first-order crossflow; > 2.4 SOSET (AP93 T6); AP09 2.1-2.2 | **differs** above 0.8 | read AP09 2.1-2.2 and AP93's transonic table; replace |
| L2 | Moore boattail factor > 1.4 | AP09 Fig. 5 (subsonic, transonic and supersonic branches) | same (supersonic only) | take AP09's whole curve with its Fig. 4 CP; re-check the subsonic branch |
| L3 | flare, slender body | SOSET above 2.4 (AP93 T6); flare pitch damping ADA375056 | differs above 2.4 | read; replace with SOSET flare lift |
| L4 | blunt cap no lift | IMNT/SOSET on the blunt nose (AP93 T6) | same physics | keep |
| L5 | Rep. 1328 carry-over | SOSET (AP93 T6), AP09 2.2 | same method | keep; check AP09 2.2 for the low-supersonic end |
| L6 | Moore afterbody increment ≤ 1.2 | AP09 2.1, Figs. 3-4 | same | take AP09's CP curve (Fig. 4) in place of the fitted decay length |
| L7 | Hoerner displacement lift | AP09 2.6 (displacement trims the boattail angle only) | differs supersonically | **done** (changelog 37): faded out supersonically |
| L8 | Allen-Perkins / Jorgensen crossflow | improved Allen & Perkins (AP93 2.0) | same family | compare the `eta`, `Cd_n` tables |
| L9 | Diederich fin slope ≤ 0.9 | lifting surface theory (AP93 T7) | Diederich approximates it | keep, or solve the lifting surface |
| L10 | Mach-box lifting surface ≥ 1.05 | 3DTWT (AP93 T7) | same | keep |
| L11 | own quartic 0.9-1.05 | empirical transonic wing (AP93 T7, refs. 3, 7) | **own vs published** | read; replace |
| L12-13 | Busemann second/third order, own ramps | empirical nonlinear wing to 180 deg (ADA277965) | differs at angle of attack | read; compare |
| L14-15 | Rep. 1307 slender body / linear theory | slender body or linear theory modified for short afterbodies, empirical nonlinear (AP93 T7) | same family | read the short-afterbody modification |
| L16-17 | fin CP: Niskanen subsonic, Mach box supersonic | lifting surface / 3DTWT (AP93 T7) | same supersonically | keep; replace the subsonic quintic with the lifting-surface CP |
| L18 | own simplified vortex model | line vortex theory with empirical modifications (AP93 T7) | differs | read; replace |
| D1-D2 | Schlichting flat plate + compressibility factor | **Van Driest II** (AP93 T6, T7) | differs | **tried, kept Barrowman's factor**: Van Driest II (adiabatic wall, r 0.89, n 0.76) made training CD0 worse subsonic (12.5 -> 13.2 %) and transonic (13.6 -> 14.3 %) and left supersonic unchanged (12.78 -> 12.76 %); the measured wall friction of Gaudet & Winter's tunnel (fig. 2: 0.95, 0.71, 0.62 of incompressible at Mach 0.8, 2.2, 2.8) is Barrowman's 0.94, 0.73, 0.64 and not Van Driest II's 0.97, 0.79, 0.72 |
| D3-D6 | Niskanen subsonic; Stoney data transonic; Taylor-Maccoll, SOSE supersonic | none subsonic; Euler-based table transonic; Van Dyke second order + MNT 1.2-2.4; SOSET + IMNT > 2.4 (AP93 T6) | supersonic same family; transonic differs | keep supersonic; compare transonic table with Stoney's data |
| D7 | own blunt weighting | MNT / IMNT on the cap (AP93 T6) | own vs published | replace |
| D8 | Stoney / Niskanen boattail drag | Wu & Aoyoma transonic; Van Dyke 1.2-2.4; SOSET > 2.4 (AP93 T6) | differs | **done (changelogs 34-35)**: the exact inviscid solution (method of characteristics), of which AP's Van Dyke (1.2-2.4) and SOSET (> 2.4) are approximations; closest of the three to Stoney's parabolic afterbodies; transonic unchanged |
| D9-D10 | Hoerner law (fitted constant) / AP base table | improved empirical base drag (AP93 2.0; ADA258753) | partly same | replace the fitted subsonic constant with the AP method |
| — | **none** | **body base pressure caused by tail fins**, improved empirical (AP93 T7; ADA258753) | **missing in Bowshock** | **tried, not adopted**: `-0.01 F3(M) (t/d)` (TR-92/509 eq. 6, Fig. 9) faded to none one chord ahead of the base (Fig. 10a), from Mach 1 (Hart's subsonic free-flight bodies show the opposite sign): training CD0 worse transonic (13.6 -> 13.9 %) and supersonic (12.8 -> 13.0 %; RM-10 L52J23A, AGARD-B TN 3300, Hart, A53D02 worse, Basic Finner better), training flights better (6.2 -> 5.9 %); the holdout RM-10 TN 3320 would gain (17 -> 13 %) but does not decide |
| D11 | modified Brazzel power on | AP02 power-on report (ADA390967) | same | keep |
| D12-D13 | Niskanen LE, Hoerner/Love TE | MNT on blunt edges; empirical trailing-edge separation drag (AP93 T7) | differs | read; compare |
| D14-D15 | shock-expansion wedges, Ackeret | linear theory + MNT 1.2-2.4; shock expansion + MNT along strips > 2.4 (AP93 T7) | same family | keep |
| D16 | **fitted** sweep relief | linear theory of the swept wing (AP93 T7) | fitted vs published | **keep**: linear conical-flow theory for the same wings (Puckett 1946) was compared with Love's measured wings (NACA Rep. 1238) when the fit was made and peaks between `x` 0.7 and 1.5 where the measurements do not (`fin_wave::swept_wave_fraction`); the published theory is the worse match to the data; its Mach blend (1.3-1.6, own) moved to 1.0-1.15 (Love's wings span `x` 0.22-2.2, the similarity variable of the fit) was checked on 11 Dec: training CD0 supersonic 9.04 -> 8.99 %, training flights 5.94 -> 5.90 %, Kline-Rogers L500 -8.3 -> -7.3 %, Kinsel +8.2 -> +11.7 % (holdout): negligible, not adopted |
| D17 | own transonic ramp | empirical transonic wave drag (AP93 T7) | own vs published | read; replace |
| D20 | own axial at angle of attack | AP09 2.7; ADA322850 | own vs published | replace |
| R1 | strip-theory pitch damping | body empirical; wings lifting surface / thin wing (AP93 T8); AP09 2.3, 2.5, 2.8 | partly same | read AP09 |
| R2 | Jorgensen crossflow damping | body empirical (AP93 T8) | differs | read |
| R4 | strip / Mach-box roll | lifting surface / thin wing (AP93 T8); AP09 2.9 | same | keep |

**Order of work** (supersonic first, as the use case asks): ~~D1 Van Driest II~~ (checked, not adopted); ~~the missing fin base-pressure term~~ (checked, not adopted); D9-D10; ~~D16~~ (kept: the theory is worse on the data); ~~D8 boattail drag~~ (done, changelogs 34-35); L1 and L3 supersonic body lift; then the transonic rows (L11, D17, D3-D6 transonic) and the rest.
