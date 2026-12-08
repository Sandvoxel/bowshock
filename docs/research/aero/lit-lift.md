> Literature review written during the 2026-12 aerodynamics rebuild (see `docs/aero-changelog.md`). Paths under `/tmp/` refer to scratch files (PDF text, digitisation, throw-away scripts) that were not kept; the methods adopted are cited in `docs/aero-references.md`.

# Normal force, centre of pressure and damping of finned slender rockets, Mach 0 to 5: a literature review for Bowshock

Prepared overnight for the Bowshock aerodynamics work; scope as assigned: body alone, fins, body-fin interference and carry-over (NACA Rep. 1307, afterbody, gap, boattail root), fin-fin and wing-tail interference, pitch and roll damping, non-linear angle of attack to about 20 degrees, and every measured CNalpha / CP / damping dataset found for finned bodies.
Written by agent `LitLift` with four slice researchers (body, fins, damping, datasets) whose full sections are Parts 1, 2, 4 and 5 below, and my own Part 3 (interference) and Part 6 (cross-cutting synthesis). Nothing was taken from RASAero, OpenRocket or other programs' code or constants; programs appear only as comparison points and are labelled MODEL OUTPUT.

## How to read this file

* **MEASURED** = wind tunnel, free flight, sounding-rocket or real flight data. **MODEL OUTPUT** = theory, CFD or another program: never truth. `[INFERENCE]` = a deduction not observed in a source. `[UNVERIFIED]` = a source I or a slice agent could not open (paywalled, HTTP 403, not on NTRS). `[2nd]` = read only in a secondary write-up. "(mine)" / "[OWN CALC]" = arithmetic, digitising or hand computation done during this review; method stated next to it.
* Reference convention: `CNalpha` per radian on the body cross-section area unless stated; `x_cp` from the nose; "cal" = body diameters; `tau = r/(r+s)` = body radius over total semispan (Rep. 1307's `r/s`).
* Section numbers inside a Part refer to that Part. Each Part is a `#` heading; the slice reports keep their own internal numbering. Long table rows may be truncated in some viewers; the file itself is complete.
* **Digitised tables** (the requested K_B(W) charts of NACA Rep. 1307) are in Part 3, section B.2-B.3. Files, scripts and the 150-300 dpi page images are in `/tmp/aero-research/pdf/`, `/tmp/aero-research/dig/` (the scratch crate that ran Bowshock as a library without editing it: `/tmp/aero-research/bfcheck/`).

---------------------------------------------------------------------------------------------------------------------------------

# Executive summary

## What the literature says, in ten findings

1. **There is no better published method for the body-fin carry-over than Pitts-Nielsen-Kaattari (NACA Rep. 1307, 1957).** The Missile DATCOM of the 1980s-90s "relies entirely on carryover factors derived from slender-body theory" (Allen, NASA TM-2001-210652), i.e. Rep. 1307's Chart 1, and was then updated with empirical carry-over factors derived from the Tri-service/NASA fin-body data (Burns & Burns, AIAA 96-3395, 1996; Allen 2001; neither opened, their factors are not published as tables that I found); Barrowman 1967 uses Rep. 1307 for both his supersonic carry-over (his Fig. 3-9 is Rep. 1307 Chart 4(b)) and its centre (Fig. 3-11 = Chart 14(b)); Niskanen/OpenRocket and Bowshock keep only the subsonic `K_T(B) = 1 + tau`.
2. **Where the `K_B(W)` charts are.** Rep. 1307 Chart 1 (slender-body, PDF p. 52), Chart 2 and 3 (linear theory for rectangular wings), **Chart 4(a) with afterbody (PDF p. 53) and Chart 4(b) without afterbody (PDF p. 54)** for `beta A (1+lambda)(1/(m beta)+1) > 4`; the carry-over's centre in Charts 14(a)/(b) (supersonic), 15 (low aspect ratio, afterbody) and 16 (subsonic). The report charts **only the two limits (no afterbody, long afterbody)**; finite afterbody lengths are treated in Lagerstrom & Graham (Douglas SM-13743, 1950) and Vira & Fan (AIAA J. 20(8), 1982, paywalled). I **digitised Charts 4(a) (18 curves) and 4(b) (8 curves)** from the NTRS scans (tables in Part 3 B.2, +-2 %), and Charts 14 and 16.
3. **For fins flush with the base the published value of `K_B(W)` is small:** 0.27 down to 0.065 between Mach 1.5 and 4.6 for the Arcas fins (slender-body 0.52), 0.18 to 0.04 for the Basic Finner (0.49). Bowshock's own-fit fade `w` leaves 0.47 to 0.18 (Arcas).
4. **Checked against measured data (my hand computation, Bowshock's own component values with the fin factor swapped):** Chart 4(b) lowers the Arcas fins-on CNalpha error from 11.7 % (all too high) to 4.1 %; the same chart under-predicts the Basic Finner by 8-14 % while the afterbody chart 4(a) reproduces it (0-5 %). So the own fit sits between the two published limits, and each data set prefers a different one (Part 3, section C). Neither data set can separate the interference from the body-alone term (Bowshock's fins-off term is itself 10-30 % uncertain).
5. **Subsonic `K_B(W)` omission is defensible for flush fins:** NASA TM-2005-213541 (4-tail rocket, measured) wants only about a quarter of the slender-body carry-over at Mach 0.6, not all of it. But **on that same data set Bowshock's whole-vehicle CP is 1.3-1.4 cal too far forward at Mach 0.6-0.9 and 0.3-0.5 cal supersonically**, CNalpha within -9..+13 % (Part 3, section C; geometry assumptions mine).
6. **Body alone:** the cylinder behind a nose carries real lift (+0.3..+1.5 per rad measured at Mach 3-6.3; about +0.8 at Mach 1.5-2; +0.15..+0.7 at Mach 0.6-1.0), but Bowshock's Syvertson-Dennis carry-over is zero up to Mach 1.5 and only 26 % on at Mach 2. A boattail loses 0.45-0.5 of its slender-body loss at Mach >= 2 but 1.6-3.2 times it near Mach 0.9-1.0 (Moore's correlation; Cohen RM E51C06 measured 0.8 of slender at Mach 1.5-2).
7. **Fins alone:** Diederich/Barrowman `CNalpha` is within 3 % of a Prandtl-Glauert lifting-surface solution for AR 0.9-3 and matches measured rectangular wings at Mach 0.4; the Mach-box supersonic solution is the NACA Rep. 1077 problem (matches measured AR 1 at Mach 2.16 to about 1-3 %). The weak points are the **fin CP at Mach 0.5-1.05** (quarter-MAC plus an aft drift where lifting-surface theory and measured wings move forward by 0.02-0.20 MAC) and the **alpha behaviour** (Busemann cubic AR-blind: measured AR >= 2 wings grow 0 to -7 % from 10 to 20 degrees at Mach 2.16 where 2-D theory gives +10 %).
8. **Non-linear alpha and interference:** the Tri-service data base (Nielsen, NASA TM-100063) shows `K_W(B)` falling toward 1 and `K_B(W)` toward 0 by alpha about 20 degrees (Mach 2.5-4.5, short afterbody). Bowshock holds the interference constant and adds Busemann growth; both effects point to **over-prediction of fin lift at 10-20 degrees** [estimate -10..-30 % from the quoted trends, not computed on tabulated data].
9. **Damping:** Bowshock's strip sum (`sum CNalpha_i (x_i - cg)^2`) has no Cm_alphadot and is **25-40 % below the measured Basic Finner pitch damping at Mach 1.8-4.3** (DREV-TM-9703 Table IX); the Sacks/Bryson slender-body sum rule `Cmq + Cm_alphadot = -CNalpha (x_end - x_cg)^2` is within +-18 % of the same data (mean 0.92). Roll damping by chord-weighted strip theory with `K_W(B)` is -1..+17 % of free-flight data above Mach 1.6 and reproduces the measured `Clp/Cl_delta` (2.17 vs 2.05-2.15). Pitch damping is second order for apogee (<= 0.11 % for a 50 % error in a toy planar model) but matters for weathercocking and roll-pitch resonance.
10. **Measured data are thinner than expected.** Tabulated sets that Bowshock does not use: DREV-TM-9703 Table IX (CNalpha, Cmalpha, **Cmq, Clp**, Mach 1.08-4.30), NASA TM-2005-213541 (machine-readable ASCII tables, Mach 0.6-3.95, 4-fin tail and body alone), NASA TM-2001-210652 (12 fin planforms on and off the body, Mach 0.6-3.95; decimals garbled in the OCR text layer), AEDC-TR-75-125 Tests 3-4 (Mach 2.36-4.63). No peer-reviewed measured-CP versus Barrowman/OpenRocket/RASAero comparison exists for a finned high-power rocket in anything found; the program comparisons are apogee only.

## One recommendation per topic (expected change relative to Bowshock today)

| # | Topic | Bowshock today | Recommendation | Expected change |
|---|---|---|---|---|
| 1 | Body: nose/tube lift versus Mach (Part 1 sect. 8A) | `CNalpha = 2` per nose; Syvertson-Dennis carry-over weight `smootherstep(1.5, 3.0, M)` (0 at Mach <= 1.5, 26 % at 2); none below Mach 1.2 | weight the carry-over `smootherstep(1.0, 1.4, M)`, add Moore's afterbody increment for Mach < 1.2 (0.055/0.145/0.25/0.335 at Mach 0.6/0.7/0.8/1.0, saturating 3 cal behind the shoulder), cone slopes from Sims SP-3007, ogive-nose CP `L - V/A_b` + 0.3 d | body-alone CNalpha +0.6..+0.9 at Mach 2 (2.3 -> ~3.1), +0.8 at Mach 1.5, +0.15..+0.7 at Mach 0.6-1.0; body CP aft 1 cal at Mach 2; whole-rocket CP only 0.05-0.2 cal aft [INFERENCE from tabulated data] |
| 2 | Body: viscous-load centroid (Part 1 sect. 8B) | `eta Cd_n` of Jorgensen, at the planform centroid | keep magnitude; distribute with Perkins-Jorgensen's effective `c_dc(x)` ramp (TN 3716) | centroid aft 0.3 d at L/d 20 (0.7 d at L/d 10); low priority |
| 3 | Boattail / flare (Part 1 sect. 8C) | `-2(1-(d_B/d)^2)` all Mach | `-K(M)(1-(d_B/d)^2)` with Moore's AP09 K(M) (1.25 at 0, 3.2 near 0.95, 2.0 at 1.4, 1.0 at 1.9, 0.85 at 2.7), cap `1.5 - 0.2 M`, CP at `l - C l_B` | at Mach >= 2 a 1-cal boattail's loss -1.02 -> -0.45 per rad; near Mach 0.9 about 30 % larger; +-40 % (one correlation, one measured set) |
| 4 | Fin, subsonic (Part 2 sect. 1.7) | Diederich/Barrowman CNalpha; CP quarter-MAC with aft drift to 0.33 MAC at Mach 0.9 | keep CNalpha; CP from a Prandtl-Glauert lifting-surface aerodynamic centre (small VLM or DeYoung-Harper) | CNalpha 0-3 %; CP -0.13..+0.12 MAC at Mach <= 0.5, forward 0.02-0.20 MAC at Mach 0.9 |
| 5 | Fin, transonic 0.8-1.2 (Part 2 sect. 2.6) | quartic CNalpha bridge; one smootherstep of CP | keep CNalpha bridge (within 10 % of measured AR 1-2); anchor CP at 0.9 (lifting surface), 1.0 (slender-wing `2/3 x_tipLE`), 1.05-1.1 (Mach-box) | CP forward 0.05-0.15 MAC across 0.8-1.0 |
| 6 | Fin, supersonic (Part 2 sect. 3.4) | Mach-box linear theory | keep; add DATCOM's leading-edge thickness correction only near sonic leading edge (`0.8 < beta/tan Lambda_LE < 1.2`) | none for sharp thin fins; -5..-20 % blunt fins in that band [INFERENCE; chart not read] |
| 7 | Interference: supersonic `K_B(W)` (Part 3 sect. F1) | own fit `w = 1/(1+(x/3.2)^2)` on slender `K_B(W)`, at fin CP | Rep. 1307 Chart 4(b) (digitised) when `beta A (1+lambda)(1/(m beta)+1) > 4`, slender otherwise; carry-over centre from Chart 14(b); finite afterbody by planar-model integration | Arcas fins-on 11.7 % -> 4.1 %; Basic Finner ~5 % -> ~10 % (prefers the afterbody chart); cited, geometry-aware |
| 8 | Interference: subsonic `K_B(W)` | `K_fb = 1+tau` (no carry-over) | keep for flush fins; add Barrowman's `K_B(T)` for fins ahead of a long afterbody | none flush; up to +25-45 % of fin-related lift with afterbody |
| 9 | Fin root on boattail, gap, cut-out | full radius; none | mean radius over the root chord; no loss for gaps < 1 % span | Arcas `tau` 0.349 -> ~0.31, fin factor -2 % [INFERENCE] |
| 10 | Fin-fin, more than 4 fins | MIL-HDBK-762 factors (via Niskanen), no roll dependence | keep; add `1 - 0.06 sin^2 2theta` (4 fins) and `1 - 0.15 cos^2(3 theta/2)` (3 fins) only when roll angle is resolved | up to -6 % / -15 % at the unfavourable azimuth |
| 11 | Wing-tail / canard | none | Rep. 1307 eq. 45 downwash term only if canard rockets are supported | up to 35-40 % of combination lift |
| 12 | Alpha nonlinearity (Part 2 sect. 4.4, Part 3 sect. E) | constant interference; AR-blind Busemann cubic; 20-degree cap | fin: no cubic growth for `beta A >= 2`, Hill's `alpha^(3/2)` increment for `beta A < 1.5`, cap at the exact plate for Mach >= 4; interference: decay `K_W(B) -> 1`, `K_B(W) -> 0` with `M sin(alpha)` between 5 and 20 degrees | fin CN at 20 degrees -9 % (Mach 2), -16 % (3), -26 % (4), -37 % (5) for AR >= 2 (before interference decay); AR <= 1 fins 0..+40 % |
| 13 | Pitch damping (Part 4 sect. P8) | strip sum, no Cm_alphadot | Sacks/Bryson sum rule `-CNalpha_total (x_end - x_cg)^2` (+ keep crossflow and jet terms) | +30-37 % supersonic, +46 % subsonic for a Basic Finner layout, +10-35 % typical tail-fin rockets |
| 14 | Roll damping (Part 4 sect. R6) | chord-weighted strip with Mach-dependent on-fin slope | keep; optional supersonic tip-loss knock-down | -5..-12 % at Mach 1.6-4.3 for AR ~ 1 fins; spin-per-cant unchanged |
| 15 | Validation fixtures (Part 5 sect. 5) | Arcas, Yuska, digitised ANF, GRM Test 1 | add DREV-TM-9703 Table IX, TM-2005-213541 configs 3 and 6, AEDC-TR-75-125 Tests 3-4; re-OCR TM-2001-210652 tables | first measured damping reference; supersonic CP beyond Arcas |

## Sources that must not be trusted blindly (flagged by the slice agents)
* Moore's boattail/afterbody curves (AP09) are a **correlation** of unpublished-here data; the measured loss of Cohen (1951) is one body.
* The Basic Finner CNalpha/CP points Bowshock uses are **digitised from replots** (Yayla 2021, ±3 %), not from the DRDC tables.
* My Rep. 1307 chart digitising is +-2 % (+-5 % at the left edge of Chart 4); the BF/Arcas/TM-2005 hand checks combine Bowshock's own body term with a swapped fin factor.
* The factor-2 convention for damping coefficients differs between sources (`q d/V` vs `q d/2V`).

---------------------------------------------------------------------------------------------------------------------------------

# Bowshock today, in one place (code read: `aero/*.rs`, `flight/dynamics.rs`, `docs/aero-references.md`)

| Quantity | Current method (summary) |
|---|---|
| Body nose, shoulder, boattail | `CNalpha = 2 (A_aft - A_fore)/A_ref` per component, Mach-independent (Barrowman); Jorgensen viscous crossflow `eta Cd_n (A_plan/A_ref) sin^2 alpha` at the planform centroid; supersonic cylinder carry-over (Syvertson & Dennis, Rep. 1328 App. C) weighted `smootherstep(1.5, 3.0, M)` |
| Fins, Mach <= 0.9 | Diederich/Barrowman slope, `K_fb = 1 + r/(r+s)`, CP quarter MAC (aft drift above Mach 0.5, Niskanen) |
| Fins, 0.9 < M < 1.05 | quartic bridge of the slope; smootherstep of CP and load share |
| Fins, M >= 1.05 | Mach-box linear theory of the exposed panels; `K_W(B) + w K_B(W)`; CP = chordwise loading centroid |
| Fins, alpha | Busemann third-order factor blended in over Mach 1.2-1.7; 20-degree cap; interference constant |
| More than 4 fins | `fin_fin_factor`: 0.948, 0.913, 0.854, 0.81, 0.75 for 5, 6, 7, 8, >8 |
| Pitch damping | `sum CNalpha_i (x_i - cg)^2` (strip), crossflow drag `|w| w` term, jet damping; no Cm_alphadot |
| Roll damping | `-sum N K CNalpha_1,on-fin A_ref arm^2` (chord-weighted strip), Mach-dependent through the fin slope, alpha = 0 |

---------------------------------------------------------------------------------------------------------------------------------

# Part 1: Body alone: normal force and centre of pressure, Mach 0-5, alpha to about 20 degrees (slice report LiftBody)

Scope: nose + tube + boattail/flare bodies of revolution without fins. Labels: **MEASURED** = wind-tunnel/free-flight data; **MODEL OUTPUT** = theory/CFD/other
programs (never truth). `[INFERENCE]` = my deduction; `[UNVERIFIED]` = could not open/confirm; `[read ±x]` = value read by eye off a plot (my reading).
Local copies of every PDF/text opened are in `/tmp/aero-research/body/` (and `/tmp/aero-research/src/` for the AP/Missile DATCOM texts).
Notation: `A_ref` = reference (max cross-section) area, `d` = diameter, "cal" = diameter, `CNa` = dCN/dalpha per rad, `x_cp` from the nose vertex unless noted.

## 0. What Bowshock does now (read from code)

* `aero/drag.rs::body_calc`: every body component gets the Barrowman/slender-body slope `CNa = 2 (A_aft - A_fore)/A_ref`, Mach independent, `x_cp = (l A_aft - V)/(A_aft - A_fore)`
  (tube: 0). Nose and shoulder: +2; boattail: negative, full slender-body value (`-2 (1 - (d_B/d)^2)`), no Mach/separation correction.
* `aero/model.rs::each_component`: adds Jorgensen's viscous term to **every** body component: `CN_visc = eta Cd_n (A_plan/A_ref) sin^2(a)`, `Cd_n(M_n = M sin a, Re_n = Re_d sin a)` of
  TR R-474 figs 1-3 (digitised, `aero/crossflow.rs`), `eta = 1` for M >= 1.4 (smoothstep from the R-474 fig 4/6 finite-length values at M = 1.0), `A_plan` per component, applied at the
  **planform centroid** of the component (`plan_cp`). The potential slope is multiplied by `sin(a)/a`.
* `aero/mod.rs::CarryOver` + `aero/nose.rs::carry_over`: supersonic loading induced on the tube(s) behind a nose from the NACA Rep. 1328 App. C closed form
  (`a g2 exp(-g2 s)` per caliber, built from a Taylor-Maccoll vertex cone + shock-expansion; vertex-cone slope taken as `2cos^2(d_v) - 0.08`). The table exists for M >= 1.05 but the weight is
  `smootherstep(1.5, 3.0, M)` (`CARRY_BLEND_LO/TOP`; the doc comment above `lift()` still says "blended in from Mach 0.9": code and comment disagree). So: **0 at M <= 1.5, 26 % at M = 2, 100 % at M >= 3**.
* No subsonic/transonic afterbody lift, no Mach dependence of nose/cone/ogive slope, no separation correction for boattails, no empirical CP shift of the nonlinear term.

## 1. Slender-body / apparent-mass theory

**Citations / URLs**
* M. M. Munk, *The Aerodynamic Forces on Airship Hulls*, NACA Report 184 (TR-184), 1924. https://ntrs.nasa.gov/citations/19930091249 [opened only through the NTRS record + its reproduction in Allen & Perkins].
* H. S. Tsien, *Supersonic Flow over an Inclined Body of Revolution*, J. Aeronaut. Sci. 5(12), Oct 1938, pp. 480-483 [UNVERIFIED text, cited by TN 3716, Rep. 1048, R-474].
* R. T. Jones, *Properties of Low-Aspect-Ratio Pointed Wings at Speeds Below and Above the Speed of Sound*, NACA TR 835, 1946. https://ntrs.nasa.gov/citations/19930091913 (slender-wing analogue; not used for bodies).
* G. N. Ward, *Supersonic Flow Past Slender Pointed Bodies*, Quart. J. Mech. Appl. Math. 2(1), 1949, pp. 75-97 [cited in R-474 ref 37, not opened].
* H. J. Allen & E. W. Perkins, NACA Rep. 1048 (below) re-derives Munk's result and shows it holds to second order in alpha: https://ntrs.nasa.gov/citations/19930090962
* H. Lamb, *The Inertia Coefficients of an Ellipsoid Moving in Fluid*, ARC R&M 623, 1918 (the k1, k2 apparent-mass factors; cited by R-474 ref 36).
* Hoerner & Borst, *Fluid-Dynamic Lift*, 1975 (1985 reprint), ch. XIX: https://archive.org/stream/FluidDynamicLiftHoerner1985/Fluid-dynamic_lift__Hoerner__1985_djvu.txt (opened, pp. 19-1..19-27).

**Equations (MODEL, incompressible or linearised supersonic, first order in alpha and slenderness)**
* Cross force per unit length (Munk 1924; Tsien 1938 for supersonic): `f(x) = 2 q alpha dS/dx`, `q = 1/2 rho V^2`, `S(x)` local cross-section area. Allen & Perkins eq. (1)-(2).
  Rep. 1048 p. 4 shows `f = q (dS/dx) sin 2alpha` also holds to O(alpha^2) (derivation from the pressure `Cp = 2 tan(beta) cos(theta) sin 2alpha + (1 - 4 sin^2 theta) sin^2 alpha` of eq. 11-12).
* Integrate from the vertex to the end `S_b` of the body: `N = 2 q alpha (S_b - S_0)`, i.e. `CNa = 2 (A_b - A_0)/A_ref` per rad (this is Bowshock's `2 (A_aft - A_fore)/A_ref`).
  Moment about the vertex `M = 2 q alpha (S_b L - V)` (V = volume) so `x_cp = L - V/S_b` for a forebody ending at `S_b`. (Allen & Perkins eq. 14-15.)
* A closed body (tail pointed) has **zero net force** in inviscid flow: positive forebody lift, equal negative afterbody lift (Hoerner ch. XIX, "Load Distribution"); only the viscous/separated real flow gives net lift.
  Hoerner eq. 2: a cone with blunt base has `C_L = sin 2alpha` on base area; eq. 26: a tapered afterbody changes the slope by `(S_B/S_0 - 1) * 0.0274 /deg` = `2 (S_B/S_0 - 1)` /rad (the slender-body boattail loss).
* Finite fineness (Munk's apparent-mass factor): moment `M = (k2 - k1) q V sin 2alpha` for a closed ellipsoid. **My evaluation of Lamb's closed form for prolate spheroids** (`k1 = a0/(2-a0)`, `k2 = b0/(2-b0)`):
  `k2 - k1` = 0.49 (L/d 2), 0.68 (3), 0.835 (5), 0.897 (7), 0.94 (10), 0.98 (20). Allen's RM A9I26 (1949) form carries this factor in the potential term (NSRDC Rep. 3645 uses `k2 - k1`, e.g. 0.939 in its code);
  Jorgensen's later form (TN D-7228, R-474) drops it (sets it to 1).
* Reference-area convention to watch: Syvertson/Allen/Perkins/Jorgensen normalise by **base** (= max) area; Hoerner by `b^2`; Barrowman by `A_ref`.

**Validity.** Slender bodies, small alpha, `beta tan(delta) << 1` (supersonic: Tsien; "reduces to Munk"), Mach-independent to first order from M = 0 to supersonic (Mach enters at second order).
**Reported accuracy.** Hoerner/Allen: forebody loading agrees "fairly well" with pressure data (Akron airship model, fineness 5.9, Rep. 1048 fig. 2) but the afterbody does not (viscosity). TN 3716 abstract: first-order/hybrid potential theories predict the
measured ogive-cylinder (fineness 10, M = 1.98) only to **alpha ~ 5 deg**.
**Use for rockets.** Valid for the nose/shoulder (and boattail sign); fails for the cylinder behind a nose (carry-over, section 5) and for CP of ogive noses (section 3).

## 2. Allen-Perkins crossflow theory and Jorgensen's extension

**Citations / URLs**
* H. J. Allen, *Estimation of the Forces and Moments Acting on Inclined Bodies of Revolution of High Fineness Ratio*, NACA RM A9I26, 1949. https://ntrs.nasa.gov/citations/19930086014 (record verified; text not opened). Superseded by NACA TN 2044 (Allen, 1950, https://ntrs.nasa.gov/citations/19930083205, opened).
* H. J. Allen & E. W. Perkins, *A Study of Effects of Viscosity on Flow over Slender Inclined Bodies of Revolution*, NACA Report 1048 (TR-1048), 1951. https://ntrs.nasa.gov/citations/19930090962 (opened, PDF `.../downloads/19930090962.pdf`). The companion RM A50L07 *Characteristics of Flow over Inclined Bodies of Revolution* (1951) was not found on NTRS [UNVERIFIED].
* L. H. Jorgensen, *A Method for Estimating Static Aerodynamic Characteristics for Slender Bodies of Circular and Noncircular Cross Section Alone and with Lifting Surfaces at Angles of Attack from 0 deg to 90 deg*, NASA TN D-7228, 1973. https://ntrs.nasa.gov/citations/19730012271 (opened). Also *Prediction of Static Aerodynamic Characteristics for Space-Shuttle-Like and Other Bodies at Angles of Attack from 0 deg to 180 deg*, NASA TN D-6996, 1973. https://ntrs.nasa.gov/citations/19730006261 (opened).
* L. H. Jorgensen, *Prediction of Static Aerodynamic Characteristics for Slender Bodies Alone and with Lifting Surfaces to Very High Angles of Attack*, NASA TR R-474, 1977. https://ntrs.nasa.gov/citations/19770026166 (opened).
* E. W. Perkins & L. H. Jorgensen, *Comparison of Experimental and Theoretical Normal-Force Distributions (Including Reynolds Number Effects) on an Ogive-Cylinder Body at Mach Number 1.98*, NACA TN 3716, 1956 (supersedes RM A54H23). https://ntrs.nasa.gov/citations/19930084497 (opened). Companion: Perkins & Kuehn, NACA TN 3715, 1956, https://ntrs.nasa.gov/citations/19930084495 (fineness-5.75 ogive-cylinder, M = 2 lift distribution; not opened).
* H. R. Kelly, *The Estimation of Normal-Force, Drag, and Pitching-Moment Coefficients for Blunt-Based Bodies of Revolution at Large Angles of Attack*, J. Aeronaut. Sci. 21(8), 1954, pp. 549-555 (impulsive-start analogy; cited in R-474 ref 22, not opened).

**Equations (semi-empirical)**
* Allen & Perkins (1951), small-angle working form (eq. 15), base-area reference `A`, `X` = reference length:
  `C_L = 2 (S_b/A) alpha + Cd_c (A_p/A) alpha^2`; `C_m = 2 [(V - S_b (L - x_m))/(A X)] alpha + Cd_c (A_p/A) ((x_m - x_c)/X) alpha^2`,
  `A_p` planform area, `x_c` = **centroid of planform area**, `Cd_c` = crossflow drag coefficient of the circular cylinder at `M_n = M sin a`, `Re_n = Re_d sin a`, times the finite-length ratio `eta`.
  The potential cross force acts midway between the normal to the axis and the normal to the wind (fn. p. 8).
* Jorgensen (TN D-7228 eq. 1-3; R-474 eq. 2.12-2.14), full angle form, 0-90 deg:
  `CN = (A_b/A_r) sin 2a cos(a/2) + eta Cd_n (A_p/A_r) sin^2 a`, `Cm = [V - A_b (L - x_m)]/(A_r X) sin 2a cos(a/2) + eta Cd_n (A_p/A_r) (x_m - x_c)/X sin^2 a` (`x_ac` = aerodynamic normal-force centre from `Cm/CN`; `a` -> `180 - a` mirror for 90-180 deg).
  `Cd_n` from R-474 figs 1-3 (1.2 below M_n ~0.4 and `Re_n` < 1.8e5; drag crisis to ~0.3 at `Re_n` 3.5-4.4e5; 1.5 at `M_n` 0.7; transonic maximum near `M_n` 1; 1.4 at 2; 1.25 beyond 5). `eta` from fig 4 (finite cylinder, subsonic).
  **TN D-7228: "for bodies at supersonic and hypersonic free-stream Mach numbers, experience to date has shown that it is best to assume eta = 1".**
* Moore's variant (AP93 eq. 22-24, NSWCDD/TR-93/91, Fig 13a): `eta(M_N) = eta_0 + (1 - eta_0) M_N/1.8` for `M_N < 1.8`, 1 above (so `eta` < 1 at the small `M_N` of rocket alpha); Cdc 1.2 or 0.4 for `M_N` < 0.4-0.5 depending on boundary-layer state, peak 1.6 near `M_N` 0.8, 1.2 by 2.5 (Fig 13b).
  Allen-Perkins 1951 appendix used `eta = 0.755` (L/d 21.1), `0.692` (13.1) (from Goldstein, vol. II).

**Validity.** Slender bodies, alpha 0-90 (R-474: 0-180), M 0.6-4 compared; supersonic better than subsonic. TN D-7228 summary: data comparisons only to alpha ~20 deg, M 2-4.
**Reported accuracy (quoted).**
* Rep. 1048: for fineness 21.1 and 13.1 ogive-cylinders (3.5-cal ogive) tested at M = 1.98, alpha 0->20+ deg: "good agreement, for most engineering purposes" for the long body; for the shorter body "calculated allowances for viscous effects depart further from experiment" yet far better than potential theory (MEASURED vs MODEL; `eta`, `Cd`, `x_c` were first taken from the 90 deg tests, then estimated).
* R-474 ch. 3: "Generally ... close agreement ... especially in the variation of CN"; sec. 3.2 (ogive-cylinders M 0.6-2.0): "aerodynamic normal-force centers are predicted best for the supersonic Mach numbers. Generally, for the subsonic Mach numbers, the predicted aerodynamic centers are more rearward on the bodies than the measured centers."
* TN 3716 (M = 1.98, fineness-3 ogive + 7-cal cylinder, Re_d 0.13e6 and 0.39e6): Allen's and Kelly's methods give "fairly accurate estimates of the total normal force" but "neither method can be expected to yield the correct pitching moment and centre-of-pressure position". MEASURED CN (base-area ref) 0.65-0.85 at 10, 1.6-1.8 at 15, 2.85-2.95 at 20 deg [read ±0.1 off fig. 12]; the Cd_c = 1.2 / 0.35 curves of fig. 12 bracket these; the hybrid-theory CP (fig. 13) sits near 1.2-1.3 d at all alpha while the measured CP runs 2.4 d (5 deg), 2.9-3.9 d (10), 4.1-4.4 d (15), 4.5 d (20) [read ±0.2 d].
* Moore: AP98/AP09 report "average accuracy ... +-10 % on CN and CA, +-4 % of body length on CP" as the **goal**; AP09 boattailed-projectile average errors (4 projectiles, partly the development data): CN 4.3 %, CP 4.1 % L (AP05: 7.5 %, 7.4 % L).

### 2.1 Where does the viscous load act? (planform centroid is not the whole story)

* Allen & Perkins (Rep. 1048 appendix, fig. 10): `x_c` of the viscous force at alpha = 90 deg was "logically assumed" to be the planform centroid. **MEASURED** 90-deg crossflow centres for bodies I (21.1) and II (13.1) lie within ~0-0.05 L of it for `M_c` 0.1-0.7 (read off fig. 10; body I ~0.57 L, body II ~0.6 L). So the planform centroid is validated **only at alpha = 90 deg**.
* At moderate alpha (the rocket range) the viscous load is **not** distributed like the planform (TN 3716 p. 10): "the effective crossflow drag coefficient starts near zero at the apex, rises to a maximum value downstream from the juncture of the nose with the cylindrical afterbody, and then decreases ... in Allen's method it is assumed constant along the body ... the centroid of this added loading is too far forward, with the consequence that the actual centre of pressure is more rearward than the viscous theory indicates."
  Physical picture: lee-side vortex pair forms and grows with distance behind the nose, analogous to a cylinder impulsively set in motion (Schwabe NACA TM 1039: cd rises from 0 to ~2.07 after ~4.5 d of travel).
* **MEASURED effective `c_dc(x)`**, fig. 9/10 of TN 3716 (fineness-3 ogive + 7-cal cylinder, M = 1.98), `c_dc / c_dc,steady` (steady-state value from the infinite cylinder at `M_n`, `Re_n`):
  correlation curve fig. 11 (laminar boundary layer or `M_n` > ~0.5; `x` normalised by `l_m` = distance from the vertex to the station where the potential (hybrid/Tsien) local cross force is minimum; for this body `l_m` ~ 5.5-6 d) [read ±0.05]:

  | x/l_m | 0 | 0.2 | 0.4 | 0.5 | 0.6 | 0.7 | 0.8 | 0.9 | 1.0 | 1.2 | 1.4 | 1.6 | 1.8 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | c_dc/c_dc,inf | 0 | 0.07 | 0.33 | 0.57 | 0.90 | 1.20 | 1.42 | 1.49 | 1.48 | 1.28 | 1.15 | 1.05 | 0.98 |

  (Allen = 1.0 everywhere; Kelly's impulsive law keeps rising to the base and overshoots aft: errors for `(l/d) tan a` > ~2.7 at fineness 10, 15 deg, although Kelly's own stated limit is 4.5.)
  Reynolds number matters: at alpha = 10 deg with transition ahead of the shoulder (Re_d 0.39e6) the effective Cd_c is ~0.7 of steady state (boundary-layer axial/crossflow "independence" fails, `M_n` < ~0.6); the 0.13e6 (laminar) data and all 15-20 deg data follow the single curve.
* **[own integration of the digitised correlation]** with strip weights `2 r(x)` of the 3-cal tangent ogive + cylinder and `l_m` = 5.7 d: mean viscous force ratio to Allen = **1.00 (0.99)**, centroid moves aft from the planform value to:
  L/d 10: 5.47 d -> 6.20 d (**+0.73 d = +7.3 % L**); 15: +0.44 d (2.9 % L); 20: +0.30 d (1.5 % L); 30: +0.17 d (0.6 % L). So the force magnitude of Allen/Jorgensen is right to ~0-+40 % locally but the load is shifted aft; the effect on CP shrinks as the tube lengthens.
* Moore's empirical correction (AP93, Fig 13c): body-alone CP shifted **aft** by 0.03 (read: "% of body length", value 0.03) for alpha >= 10 deg at M <= 0.9 and M >= 2.5, 0 between M 1.1 and 1.5, linear ramps in between (0 at alpha = 0, full at 10 deg). AP98 (sec. 3.2.2): nonlinear CP = planform centroid, plus this table. AP93 Fig 14 (12.33-cal tangent-ogive cylinder, 3-cal nose, M = 3.5, data = Tri-Service database ref 36): MEASURED CP 3.0 cal (5 deg), 4.75 (10), 5.3 (15), 5.7 (20), 6.05 (30); AP81 (constant planform-centroid CP) 3.4, 4.15, 4.9, 5.25, 5.6 [read ±0.1 cal] = 0.5-0.6 cal (4-5 % L) too far forward at 10-20 deg; AP93 within 0.1-0.25 cal.
* Missile DATCOM uses the same Allen-Perkins + Jorgensen engine for CN-viscous / Cm-viscous (Table 29 of the 2011 manual: "Jorgensen viscous crossflow, NASA-TR-R-474; AEDC-TR-75-124"), i.e. planform centroid there too (I could not open the code).
* Nielsen's *Missile Aerodynamics* (1960): not available (borrow-only on archive.org); no equation for a viscous-load centroid other than the above found. Jorgensen R-474 ch. 1 points to Wardlaw/Thomson/Kelly impulsive-flow models for the distribution (Thomson, WRE-Rep. 782, 1972) but offers no closed form.

**Use for rockets.** Magnitude: keep `eta Cd_n`; the data support `eta` ~ 1.0 at M ~ 2 (mean effective ratio 1.0-1.4 above) rather than Moore's 0.65-0.75 at `M_N` < 0.4. Centroid: shifts aft 0.2-0.4 cal on a 15-25-cal body.

**Hand evaluation of the current Bowshock formula** (not a Bowshock run; formula + R-474 `Cd_n` values read from `crossflow.rs`) for the TN 3716 body: `A_plan/A_ref = 11.47`, `x_c` = 5.47 d, slender CP 1.39 d, `Cd_n` 1.22 / 1.40 / 1.50 at 10 / 15 / 20 deg, `eta` = 1, carry-over weight 0.26:
CN ~ 0.82 / 1.67 / 2.79 vs MEASURED 0.65-0.85 / 1.6-1.8 / 2.85-2.95 (within ~+-10 %); CP ~ 3.65 / 4.14 / 4.41 d vs measured 2.9-3.9 / 4.1-4.4 / 4.5 d. [INFERENCE] The agreement partly rests on compensating errors
(missing carry-over lift near the shoulder, viscous centroid too far forward).

## 3. Mach dependence of nose CNa and CP

### 3.1 Cones at incidence (MODEL OUTPUT, exact inviscid conical flow)
* Stone (J. Math. Phys. 27, 1948, 67-81), Kopal (MIT Tech. Rep. 3 "Tables of Supersonic Flow Around Yawing Cones", 1947; Rep. 1 for alpha = 0), Ferri, *Supersonic Flow around Circular Cones at Angles of Attack*, NACA TR 1045, 1951 (https://ntrs.nasa.gov/citations/19930090960; = TN 2236, https://ntrs.nasa.gov/citations/19930083129, opened).
* J. L. Sims, *Tables for Supersonic Flow Around Right Circular Cones at Small Angle of Attack*, NASA SP-3007, 1964. https://ntrs.nasa.gov/citations/19640015103 (opened). Table 2 = `(dCN/dalpha)_{alpha=0}` on **base area**, cone half angle 2.5-30 deg, M 1.5-20 (the CP follows from eq. 36, results identical to Kopal's); the cone CP stays at ~2/3 L (slender limit; Rep. 1328 Table II: 4.67 d = 2/3 x 7 d; Hoerner: 64-65 % L measured).
  Selected values (my transcription of Table 2; ideal gas gamma = 1.4):

  | half angle | M 1.5 | 2 | 3 | 5 | 8 | 20 |
  |---|---|---|---|---|---|---|
  | 5 deg | 1.934 | 1.918 | 1.892 | 1.872 | 1.889 | 1.969 |
  | 10 deg | 1.828 | 1.818 | 1.820 | 1.857 | 1.903 | 1.958 |
  | 15 deg | 1.719 | 1.731 | 1.765 | 1.818 | 1.858 | 1.891 |
  | 20 deg | 1.606 | 1.637 | 1.686 | 1.739 | 1.770 | 1.791 |
  | 25 deg | 1.485 | 1.527 | 1.580 | 1.627 | 1.650 | 1.665 |

  Newtonian cone: `CNa = 2 cos^2(delta)` (Rep. 1328 Table I "Newtonian impact": 1.99 / 1.98 / 1.95 for fineness 7 / 5 / 3 cones), within ~5 % of the exact value for M >= 3 (e.g. 20 deg, M 3: 1.766 vs 1.686 = +5 %). Bowshock's vertex-cone `2cos^2 d - 0.08` reproduces the table to <= 0.04 at 5/10/20 deg, M 3 (5 deg: 1.905 vs 1.892; 10 deg: 1.860 vs 1.820; 20 deg: 1.686 vs 1.686).
* Consequence: a cone has `CNa` 1.82-1.93 at half angle 5-10 deg (fineness 5.7-2.8; measured nose-alone cones 1.83-1.97) and 1.5-1.8 at 20-25 deg, not 2.0 (Bowshock uses 2.0): -4 to -9 % for fineness 3-6 cones, -10 to -25 % for cones of fineness 1-1.4.

### 3.2 Generalized / second-order shock expansion (curved noses)
* A. J. Eggers & R. C. Savin, NACA TN 2579 (1951) https://ntrs.nasa.gov/citations/19930083341; Eggers & Savin, *A Unified Two-Dimensional Approach to the Calculation of Three-Dimensional Hypersonic Flows, with Application to Bodies of Revolution*, NACA Report 1249, 1955 (supersedes TN 2811) https://ntrs.nasa.gov/citations/19930090997; Eggers, Savin, Syvertson, J. Aeronaut. Sci. 22(4), 1955, 231-238.
* R. C. Savin, *Application of the Generalized Shock-Expansion Method to Inclined Bodies of Revolution Traveling at High Supersonic Airspeeds*, NACA TN 3349, 1955. https://ntrs.nasa.gov/citations/19930084190 (opened): surface streamlines = meridians, flow in meridian planes.
  Valid for `M/f_n` >~ 1 and alpha less than ~ half the semivertex angle (fair to ~1); compared with surface pressures and shock shapes at M 3.00-5.05, alpha <= 15 deg, ogives fineness 3, 5 and cones.
* C. A. Syvertson & D. H. Dennis, *A Second-Order Shock-Expansion Method Applicable to Bodies of Revolution Near Zero Lift*, NACA Report 1328 (TR-1328), 1957 (supersedes TN 3527). https://ntrs.nasa.gov/citations/19930091011 (opened).
  Equations (as in `aero/nose.rs` docs): pressure over a tangent element `p = p_c - (p_c - p_2) e^{-eta}`; normal-force derivative eq. (14): `dCN/dalpha = (2 pi/A) integral Lambda r dx` (base area `A`; my reading of the OCR) with `Lambda` the loading on a unit-radius normal disk, obtained by differentiating the pressure formula with respect to alpha and using the tangent cone's own slope `dCN/dalpha|_cone` (their Fig. 4: 1.6 at 24 deg to 2.0 at 0); slender limit `Lambda -> 2 dr/dx` => 2 (A_b - A_0)/A_ref. `dCM/dalpha` eq. (21) neglects axial-force variation.
  **Validity: M/f_n between 0.4 and 2 (tests 0.43-2.09)**; M 3.00-6.28; fineness 3-7 cones and tangent ogives alone and with 2-10-cal cylinders. **Accuracy (the report's own statement): `dCN/dalpha` (base-area ref) within +-0.2 per rad, CP within +-0.2 d; experimental uncertainty +-0.15 to +-0.25 per rad and +-0.10 to +-0.20 d** (Ames 10x14 in tunnel, Re_d 0.15-0.79e6, slopes from alpha -2..+4 deg).
  Caveats: reduces to slender-body theory for M/f_n -> 0; the upper limit is `beta tan(delta)` ~ 2.5; boattailed bodies need a special approximation (p_c = p_inf, dCN/dalpha ~ 2 gave "reasonable results for moderate boattail", p. 12). Generalized shock expansion alone is poor once `M/f_n` falls below 1 with a long afterbody; impact theory is good only for noses alone.
* **MEASURED data of Rep. 1328 Tables I-II** (CN slope `dCN/dalpha` per rad on base area / `x_cp` in d from vertex; `a` = cylinder length in cal; my transcription from the page images; M = 3.00 | 6.28):

  | nose | a=0 | a=2 | a=4 | a=6 | a=10 | slender-body (Barrowman) x_cp |
  |---|---|---|---|---|---|---|
  | cone f_n=7 | 1.97/4.75 \| 1.92/4.74 | 2.52/5.56 \| 2.31/5.40 | 2.69/5.63 \| 2.58/5.80 | 2.78/5.85 \| 2.81/6.31 | 2.84/6.32 \| 2.99/6.74 | 4.67 for all a |
  | cone f_n=3 | 1.86/2.08 \| 1.88/2.03 | 2.72/2.70 \| 2.58/2.52 | 3.15/3.10 \| 2.87/3.16 | 3.25/3.10 \| 3.19/3.50 | 3.37/3.51 \| 3.37/3.77 | 2.00 |
  | ogive f_n=7 | 2.51/3.79 \| 2.23/3.65 | 2.72/4.12 \| 2.58/4.20 | 2.84/4.32 \| 2.83/4.70 | 2.84/4.40 \| 2.96/5.10 | 2.85/4.55 \| 3.24/5.58 | 3.26 |
  | ogive f_n=5 | 2.47/2.70 \| 2.12/2.62 | 2.75/3.02 \| 2.57/3.13 | 2.95/3.35 \| 2.78/3.60 | 3.01/3.50 \| 3.01/4.00 | 3.06/3.75 \| 3.31/4.32 | 2.33 |
  | ogive f_n=3 | 2.28/1.65 \| 1.83/1.53 | 2.98/2.12 \| 2.44/2.10 | 3.25/2.45 \| 2.61/2.45 | 3.20/2.49 \| 2.67/2.66 | 3.32/2.60 \| 2.90/3.05 | 1.39 |

  (slender-body column = `L - V/A_b` for the nose; same for any tube length because the slender-body cylinder carries no load; ogive values are mine, exact tangent-ogive volume.) Takeaways (MEASURED):
  (i) nose alone: cones 1.83-1.99 (Newtonian 2cos^2 d right to ~0.1); tangent ogives 2.51 -> 2.23 (f_n 7), 2.47 -> 2.12 (5), 2.28 -> 1.83 (3) as M goes 3 -> 6.3: **falls with Mach**, above 2 at M = 3 (Newtonian 1.86-1.97 under-predicts by 0.4-0.55, up to 20-25 %, at M = 3);
  (ii) a cylinder adds +0.3 (f_n 7 ogive, M 3) to +1.5 per rad (f_n 3 cone: +1.5; f_n 7 cone: +0.9; f_n 3 ogive: +1.0) and moves the CP aft 1.2-1.7 d beyond the slender-body CP at M = 3 for a 10-cal tube (cone 7: 6.32 vs 4.67; ogive 5: 3.75 vs 2.33; ogive 3: 2.60 vs 1.39);
  (iii) the nose-alone CP of an ogive is 0.26-0.53 d **aft** of `L - V/A_b` (3.79 vs 3.26 (f_n 7), 2.70 vs 2.33 (5), 1.65 vs 1.39 (3) at M = 3), cones agree to <= 0.1 d.
  Van Dyke hybrid / first-order potential in the same table: 2.25 (cone 7, a=10, M = 3) vs measured 2.84 (and 2.84 vs 3.37 for the cone-3), i.e. the potential theories **miss part of the carry-over** even at low `beta tan(delta)` (report p. 9), while the second-order shock-expansion gives 2.86.

### 3.3 Van Dyke second-order / hybrid theory (low supersonic, M ~ 1.2-2.5)
* M. D. Van Dyke, *First- and Second-Order Theory of Supersonic Flow Past Bodies of Revolution*, J. Aeronaut. Sci. 18(3), Mar 1951, pp. 161-179 (DOI 10.2514/8.1896; "hybrid" = second-order axial + first-order (Tsien) crossflow). NACA TN 2200 / TR 1081, *A Study of Second-Order Supersonic Flow Theory* (https://ntrs.nasa.gov/citations/19930090965, 1952); NACA TN 2744, *Practical Calculation of Second-Order Supersonic Flow Past Nonlifting Bodies of Revolution*, 1952 (https://ntrs.nasa.gov/citations/19930083480, opened; sample calculation compared with characteristics); NACA TN 4281, *Second-Order Slender-Body Theory - Axisymmetric Flow*, 1958 (https://ntrs.nasa.gov/citations/19930085076).
  (NASA TR R-47 and NACA TR 1274 as named in the assignment: I could not match either to a Van Dyke lift paper; [UNVERIFIED], not used.)
* Moore (AP98 p. 4-5): the hybrid gives second-order axial-force accuracy but only first-order normal force; usable "down to M = 1.2" and "typically ... upper Mach number about 2 to 3", surface slope must be below the Mach angle. AP98: starts at M 1.2, below 1.8 hybrid + modified Newtonian, 1.8-6 SOSE + MNT, >6 improved Newtonian.
* **MEASURED vs hybrid**: TN 3716 (M = 1.98, alpha 5-20): hybrid Cp at the vertex too large at all alpha; good agreement only at alpha ~ 5 deg; loading on the cylinder afterbody "considerably greater than calculated" even at 5 deg; first-order and hybrid differ little except at the vertex. Syvertson Table I: hybrid CNa within 0.0-0.6 of experiment, worse for f_n 3, long tubes.

### 3.4 Newtonian / modified Newtonian (M >~ 5)
* `Cp = 2 sin^2(delta_eq)`, `sin(delta_eq) = sin(theta) cos(a) - sin(a) cos(theta) cos(phi)` (AP98 eq. 1-2; theta local surface slope, phi meridian angle); modified Newtonian `Cp = Cp_max cos^2(...)`, `Cp_max` from the pitot (Rayleigh) ratio. Cone: `CNa = 2 cos^2(delta)`; a cylinder is not lifted (pure crossflow `Cd_n -> 1.25-1.3`, R-474 fig 1 inset). DeJarnette et al.'s pointed-cone-at-incidence pressure (AP98 eq. 4-5) adds slender-body and Newtonian pieces: used for M 1.8-6.
* Accuracy: Syvertson Table I Newtonian columns, nose alone vs MEASURED: 1.97 vs 1.92-1.97 (cone 7, M 3-6.3), 1.95 vs 1.83-1.88 (cone 3), 1.97/1.95/1.86 vs 2.51/2.47/2.28 (ogives 7/5/3 at M 3; errors 0.4-0.55) and vs 2.23/2.12/1.83 at M 6.3 (errors 0.03-0.26).

## 4. Production codes: how they split the Mach range

### 4.1 USAF DATCOM and Missile DATCOM
* USAF Stability and Control DATCOM (Hoak, Finck et al.), sec. 4.2.1 (body normal force) [UNVERIFIED, not opened]. The NSRDC Rep. 3645 (B. F. Saffell, M. L. Howard, E. N. Brooks, *A Method for Predicting the Static Aerodynamic Characteristics of Typical Missile Configurations for Angles of Attack to 180 Degrees*, 1971, archive.org `DTIC_AD0729009`, opened; DATCOM is among its references) writes Allen's body lift as a linear term with apparent-mass factor `k2 - k1` plus nonlinear `eta Cdc (A_p/A_ref) sin^2 a`, `eta`, `Cdc` from figures; "although this expression ... is independent of the nose shape, good agreement ... is indicated".
* W. B. Blake, *Missile DATCOM: User's Manual - 1997 FORTRAN 90 Revision*, AFRL-VA-WP-TR-1998-3009 (supersedes WL-TR-93-3043), archive.org `DTIC_ADA344707` (opened: input/guidance only, no body equations): hybrid is the default supersonic body method for M > 1.2, **SOSE "should be selected if any Mach number is higher than 2.0"**, the Newtonian method (`HYPER`) is available above 1.4 and "should normally be selected at Mach numbers greater than 6"; body pressures are printed only for alpha <= 15 deg with hybrid/SOSE. (The NPS thesis A. S. Dunn 1989, DTIC ADA225403, describes the angle-of-attack effects in Missile DATCOM as "an extension of the Allen and Perkins method, as expanded by Jorgensen".)
* Rosema, Doyle, Auman, Underwood (US Army AMRDEC) & Blake, *Missile DATCOM User's Manual - 2011 Revision*, AFRL-RB-WP-TR-2011-3071, DTIC ADA548461 (archive.org, opened `mdatcom11.clean.txt`), **Table 29 (body alone)**:
  * CN/Cm-potential, M <= 1.2: option 1 empirical (nose-cylinder: MBB charts TN-WE-2-9769; boattail: NSWC charts NSWC-TR-81-156; flare: Army AMCP 706-280), option 2 slender-body theory; M > 1.2: second-order shock expansion (NSWC-TR-81-156), Van Dyke hybrid, modified Newtonian (NASA TN D-176);
  * CN/Cm-viscous: Jorgensen (R-474) + AEDC-TR-75-124, all Mach; CA-alpha: Allen & Perkins (TR-1048) subsonic/transonic.
  I did not find a published error table for body-alone CN in these manuals; the NPS thesis (A. S. Dunn 1989, DTIC ADA225403) reports "a maximum deviation ... in the 15-60 deg range" for Allen-Perkins + Jorgensen (qualitative).

### 4.2 Moore's Aeroprediction (AP) family (NSWC)
* F. G. Moore, *Approximate Methods for Weapon Aerodynamics*, Progress in Astronautics and Aeronautics vol. 186, AIAA, 2000, 464 pp, ISBN 1-56347-399-2 (DOI 10.2514/4.473999) [not opened; its methods are summarised in the reports below].
* F. G. Moore, *Body Alone Aerodynamics of Guided and Unguided Projectiles at Subsonic, Transonic, and Supersonic Mach Numbers*, NWL TR-2976, Nov 1972 (AP72 foundation; cited in AP98 ref. 6) [not opened].
* Moore, Hymer & McInville, *Improved Aeroprediction Code. Part 1*, NSWCDD/TR-93/91, May 1993 (DTIC ADA266015; archive.org `DTIC_ADA266015`, opened). Moore, McInville & Hymer, *The 1998 Version of the NSWC Aeroprediction Code Part I*, NSWCDD/TR-98/1, Apr 1998 (ADA342842, opened). F. G. Moore & L. Y. Moore, *The 2009 Version of the Aeroprediction Code: The AP09*, API Report No. 3 (API-08/03), Jan 2008 (ADA475563, opened), also J. Spacecraft Rockets 45(2), 2008, 270-281, DOI 10.2514/1.29687 (*Improved Aerodynamics for Configurations with Boattails*; https://arc.aiaa.org/toc/jsr/45/2). Moore & Swanson / other reports: not opened.
* Structure (AP98/AP09): `CN = CN_L + CN_NL`; `CN_NL = eta Cdc (A_p/A_ref) sin^2 a` (Allen-Perkins), where AP98 removes a body length of two root chords at the fins from the area that gets the low supercritical `Cdc`; `x_cp,L` from the linear theory/empirical charts, `x_cp,NL` = planform centroid, + the empirical CP-shift table (Fig 13c).
  Linear term by Mach: **M < 1.2 (AP09 sec. 2.1)**: nose `CNa = 2.0` (replacing earlier cone-derived charts: "even though the nose shape was anything but slender, the SBT value of 2.0 was actually more accurate" against short/truncated ogive data), nose CP `l_n - vol_n/(pi R^2)` (slender-body); afterbody increment Fig 3 and CP Fig 4; boattail Fig 5 + eq. 2A/2B (section 5). **M 1.2-1.8**: Van Dyke hybrid + MNT. **M 1.8-6**: SOSE + MNT with DeJarnette's tangent-cone-at-alpha loading. **M > 6**: improved Newtonian.
  Boattail factor for SOVD/SOSE bodies (AP09 eq. 6C, applied to the boattail's force and moment): `BF = M/2` for `l_B < 1` cal, an interpolating expression in `l_B` and M for 1 < l_B < 3 (garbled in my OCR copy), `BF = 1` for M > 2, `l_B > 3` or flares. **Moore found that the hybrid/SOSE method over-predicts the (negative) boattail normal force for short-to-moderate boattails** (body CN too low, CP too far forward), corrected empirically by trial and error on four boattailed configurations.
* Accuracy statements (Moore's own): see sec. 2; AP09 mortar cases show the body-alone CP predicted "17 cal ahead of the nose at low alpha" by AP05 vs "3 cal ahead" by AP09 for the 60 mm M49A4 mortar; AP05/AP09 normal force too high at low alpha for XM984 mortar bodies.

## 5. Afterbody lift, boattail and flare

**Citations / data**
* AP09 (above), Figs 3-5, eq. 2A-2C (MODEL: Moore's empirical correlation of Wu & Aoyama (transonic), Spring and Given & Spring (afterbody), and "several more recent data bases" for boattails: **correlation, not primary data**).
* Hoerner & Borst ch. XIX (above): boundary-layer displacement increases cylinder-afterbody lift by "(0.0001 to 0.0002) l/d per degree" on `b^2` reference (eq. 8, ~ +0.007-0.015 l/d per rad on base area; ~10 % of 2.0 for l/d ~ 10); "a full shape of the afterbody ending in a blunt base ... reduces or may even eliminate any negative loading, so that the resultant normal force is increased to two- or threefold compared to ... streamline bodies ending in a point"; "As soon as the afterbody is made tapering it begins to produce a negative lift force ... neutral point forward".
* R. L. Hamner & A. D. Leff (Lockheed-Huntsville for NASA MSFC), *Linear Aerodynamic Loads on Cone-Cylinders at Mach Numbers from 0.7 to 2.0*, NASA CR-413, March 1966. https://ntrs.nasa.gov/citations/19660010161 (opened; PDF `.../downloads/19660010161.pdf`). **MEASURED/compiled design curves** (MSFC 14-in trisonic tunnel + literature): cone semivertex 10-40 deg, cylinder to 6 cal, M 0.7, 0.8, 0.9, 0.95, 1.0, 1.1, 1.2, 1.5, 2.0, slopes over alpha -4..+4; carpet plots of cylinder normal-force buildup (Fig. 7), pitching-moment buildup (Fig. 8), local slope distributions (Fig. 6). Not tabulated. Boundary-layer separation at the cone-cylinder juncture strongly alters the load for some cone angles/Mach.
  Readings from Fig. 7 [read ±0.15]: 10 deg cone: `CNa` 1.85 (cone alone) -> ~2.55 at 6 cal (M 0.7); ~1.9 -> ~2.8 (M 1.5); ~1.9 -> ~3.1-3.2 plateau by 3-5 cal (M 2.0).
* R. J. Muraca, NASA TN D-3283, *An Empirical Method for Determining Static Distributed Aerodynamic Loads on Axisymmetric Multistage Launch Vehicles*, 1966. https://ntrs.nasa.gov/citations/19660010176 (opened): generalized empirical loading functions for cones, tangent ogives, spherical segments, cylinders, frustums and **boattails** in the linear alpha range (boattail loading figs. 10-11: separation, Reynolds and component-interaction effects acknowledged; plotted).
* R. J. Cohen, *Aerodynamic Characteristics of Four Bodies of Revolution Showing Some Effects of Afterbody Shape and Fineness Ratio at Free-Stream Mach Numbers from 1.50 to 1.99*, NACA RM E51C06, 1951. https://ntrs.nasa.gov/citations/19930086608 (opened). **MEASURED** (Lewis 8x6 ft, Re_L ~ 35e6, alpha 0-10 deg, M 1.50/1.60/1.79/1.99; body = 7.5-cal parabolic nose + 2.7-cal cylinder, then +2-cal cylinder (S_b/S_max = 1) or +2-cal boattail (S_b/S_max = 0.367 i.e. d_B/d = 0.61, half angle ~5.6 deg [own arithmetic]); fineness 12.2 and 14.2).
  CL (max-area reference) [read ±0.01 off fig. 2, fineness 12.2]:

  | alpha | cylinder model | boattail model | linearised potential theory (boattail) |
  |---|---|---|---|
  | 2 deg | 0.085 | 0.05 | 0.03 |
  | 8 deg | 0.36-0.42 | 0.29-0.35 | 0.10 |
  | 9-10 deg | 0.52-0.62 (10 deg) | 0.37 (9 deg) | 0.12 |

  Findings: lift nearly independent of Mach at small alpha, rising with Mach at larger alpha; boattailing lowered lift by **~0.035 at 2 deg (-1.0 per rad, i.e. 0.8 of the slender-body loss 2 (1 - 0.367) = 1.27)** and **~0.08 at 8 deg (vs slender-body -0.18)**; CP moved forward and the CP rear-shift with alpha was ~30 % L (boattail) vs ~12 % L (cylinder); the CP of the boattail model was "ahead of the base" (viscous Allen method too far forward by Cohen's comparison), while for the cylinder models Allen's method predicted CP accurately (but overestimated lift; Cd,c = 1.2, constant, with `eta = 0.72`).
  Extra results: pitching moment about the max-diameter station increases with boattailing, ~independent of Mach; boattail convergence 0.074 (RM-10 body) vs 0.174 changed pitching moment, not lift.
* ESDU 87033, *Normal force and pitching moment of conical boat-tails* (abstract seen only through a search snippet, page paywalled): empirical, M 0.2-5, alpha to 90 deg, fineness 3-13, boat-tail angles 2.5-10 deg; change in CN predicted within 0.05 (<0.5) or 10 % [UNVERIFIED, proprietary].
* Moore Fig 4 (AP09): centre of pressure of the afterbody-induced lift for M < 1.2, `(x_cp)_a = l_n + [(x_cp)_a/l_a] l_a` with the ratio 0.5 (l_a -> 0), 0.35 (1 cal), 0.29 (2), 0.26 (3), 0.245 (>= 4.5) [read ±0.01].

**Moore's empirical subsonic/transonic correlation (AP09, MODEL; read ±0.02 off figs. 3-5)**
* Afterbody increment `Delta CNa` (per rad, on `A_ref`, saturates ~3-4 cal behind the shoulder): ~0 for M <= 0.4; 0.055 (M 0.6); 0.145 (0.7); 0.25 (0.8); 0.335 (1.0); 0.19 (1.2; revised in AP09).
* Boattail: `-(CNa)_B / [1 - (d_B/d_r)^2]` vs `+-sqrt(|M^2 - 1|)` (negative = subsonic): about 1.25 (M = 0), peaks 3.2 (AP09; AP05 3.65) near M 0.9-0.97, falls through the slender-body value 2.0 at M ~1.4 (abscissa ~1), 1.0 at M ~1.9 and 0.85 at M ~2.7. **So at M >= 2 the boattail loses only ~0.45-0.5 of the slender-body loss; near M 0.9-1.0 up to 1.6-1.8 times it.**
  Cap on magnitude (eq. 2B): `(CNa)_B,max = -1.5 + 0.2 M` for 0.5 < M < 1.2, -1.5 below 0.5. Boattail CP (eq. 2A, AP09): `x_cp,B = l - C l_B` (`l` = body length to the end of the boattail, `l_B` boattail length in cal, i.e. `C l_B` ahead of the base): `C = 0.75` for `l_B <= 1`; for `1 < l_B < 2`, `C = (0.243 - 0.286 M) l_B + 0.507 + 0.286 M` (0.5 < M < 1.2) or `0.65 + 0.1 l_B` (M < 0.5); for `l_B > 2`, `C = 0.993 - 0.286 M` (0.5 < M < 1.2) or 0.85 (M < 0.5). Slender-body places the CP too far aft for long boattails (Moore).
* AP09 result for four boattailed projectiles (Fig. 27, comparisons with data used in development): average normal-force / CP errors fell from 7.5 % / 7.4 % L (AP05) to 4.3 % / 4.1 % L (AP09); the "Hi Frag" projectile with the longest boattail: CN 12.6 % -> 3.9 %, CP 8.2 % -> 1.2 % L.

## 6. Subsonic and transonic body CNa

* Below M ~ 0.4 the slender-body value `2 (A_b - A_0)/A_ref` plus Hoerner's boundary-layer displacement increment (~+10 % for l/d ~ 10) is the published baseline (AP09: ~0 below 0.4); Hoerner Fig. 11 gives measured `dC_L/dalpha` of streamline bodies vs fineness (plot). Nose CP = slender-body value: Hoerner (sec. 4, "Static stability", p. 19-20): neutral point of cylindrical bodies with a streamline nose "at 2/3 of nose length for conical shape, at 1/2 of length for ogive" (`L - V/A_b` gives 0.46-0.47 of the nose length for tangent ogives, fineness 3-7, vs MEASURED 0.54-0.55 at M 3, section 3.2).
* M 0.6-1.2: afterbody lift builds up with Mach (Moore Fig 3: 0.055 -> 0.335 per rad, saturating after ~3 cal of tube). CR-413 (10-deg cone, 6 cal, M 0.7): 1.85 -> 2.55, i.e. +0.7 over the cone alone (+0.55 over 2.0), about 4x Moore's +0.145 at M 0.7; nose type (10-deg cone vs ogives) and the cone-cylinder separation CR-413 describes are candidate causes [INFERENCE]. Both sources agree on a monotone rise with Mach to M ~ 1 and saturation with tube length.
* MEASURED (plots only): Jorgensen & Nelson, NASA TM X-3128 (Dec 1974), https://ntrs.nasa.gov/citations/19750004825 (opened): tangent-ogive noses of fineness 2.5, 3.0, 3.5, 5.0 on a 7-cal cylinder (plus rounded tip, strakes), **M 0.6, 0.9, 1.2, 1.5, 2.0**, alpha 0-58 deg, Re_d 2.2e5-6.5e5 (M 0.6/0.9), 3.8e5 (M >= 1.2); CN, Cm, `x_ac` plotted, no tables. R-474 compares them with Allen/Jorgensen: CN well predicted, CP too far aft at M 0.6-0.9, best at M >= 1.2.
* Transonic note [UNVERIFIED]: Hamner/Leff report a near-normal shock on the cylinder at M 0.9-1.1 and a cone-angle-dependent separation Mach (Fig. 2); Bowshock has no transonic body effects.

## 7. Measured datasets (body alone) that a rocket code can be checked against

| source | configuration | Mach | alpha | quantity | access | form |
|---|---|---|---|---|---|---|
| Syvertson & Dennis, NACA Rep 1328 (1957), Tables I-II | cones/tangent ogives f_n 3, 5, 7, + 0-10 cal cylinders, Ames 10x14 | 3.00, 4.24, 5.05, 6.28 | slope at 0 (from -2..+4) | `dCN/dalpha` (base area), `x_cp/d` | https://ntrs.nasa.gov/citations/19930091011 | **tabulated** (also fig 7-9) |
| Perkins & Jorgensen, NACA TN 3716 (1956) | f_n 3 ogive + 7-cal cylinder, Ames 1x3 | 1.98 | 0-20 | local Cp (Table I), local cn, CN, Cm, `x_p/d`, Re_d 0.13e6/0.4e6 + turbulence grid | https://ntrs.nasa.gov/citations/19930084497 | Cp **tabulated**; loads plotted (figs 7-13) |
| Perkins & Kuehn, NACA TN 3715 (1956) | f_n 5.75 ogive-cylinder | 2.0 | to ~20 | lift distribution | https://ntrs.nasa.gov/citations/19930084495 | plotted [UNVERIFIED] |
| Allen & Perkins, NACA Rep 1048 (1951) | ogive(3.5 cal)-cylinders L/d 21.1, 13.1 | 1.98 (alpha), 0.1-0.7 `M_c` (90 deg) | 0-20+, 90 | CL, Cm, CP, Cd_c, `x_c` | https://ntrs.nasa.gov/citations/19930090962 | plotted |
| Cohen, NACA RM E51C06 (1951) | parabolic-nose bodies L/d 12.2, 14.2 ± boattail | 1.50-1.99 | 0-10 | CL, Cm, CP, CD, base pressure | https://ntrs.nasa.gov/citations/19930086608 | plotted (geometry tabulated) |
| Hamner & Leff, NASA CR-413 (1966) | cones 10-40 deg + cylinders <= 6 cal | 0.7-2.0 | slopes, -4..+4 | local/total CNa, Cm slope buildup | https://ntrs.nasa.gov/citations/19660010161 | design curves (carpet plots) |
| Jorgensen & Nelson, NASA TM X-3128 (1974) | ogive (2.5-5) + 7-cal cylinder; Ames 6x6 | 0.6, 0.9, 1.2, 1.5, 2.0 | 0-58 | CN, Cm, CA, `x_ac` | https://ntrs.nasa.gov/citations/19750004825 | plotted |
| Jernell, NASA TM X-1658 (1968) (R-474 ref 63) | 3 cone-, 4 ogive-cylinders, Langley UPWT, Re_d 1.25e5 | 1.50-2.86 | -5..180 | CN, CA, Cm, `x_ac` | NTRS 19680026721 https://ntrs.nasa.gov/citations/19680026721 (record only) | plotted [not opened] |
| Landrum, NASA TM X-3558 (1977) | six bodies of revolution, 192 pressure taps each | 1.6, 2.3, 2.96, 4.63 | -4..60 | surface Cp (integrate for CN/CP) | https://ntrs.nasa.gov/citations/19780002085 | **tabulated Cp** (149 pp) [not opened beyond abstract] |
| Savin, NACA TN 3349 (1955) | ogives f_n 3, 5, cones | 3.00-5.05 | <= 15 | surface pressure, shock shape | https://ntrs.nasa.gov/citations/19930084190 | tables [not read in detail] |
| Jorgensen & Treon, NASA TM X-580 (1961) | rocket-booster model | 0.6-4 | 0-180 | CN, Cm | cited in R-474 ref 7 [UNVERIFIED] | plotted |
| Tri-Service data base (Moore AP93 ref 36) | 12.33-cal tangent-ogive cylinder (3-cal nose) | 3.5 | 0-30 | CN, `x_cp` (cal) | via AP93 Fig 14 | plotted [source not opened] |

(Stoney, TR R-100, is zero-lift drag only and gives no lift data.)

## 8. Recommendations for Bowshock (one per sub-topic)

### A. Nose + tube linear lift vs Mach (carry-over weight and subsonic floor)
**Now:** `CNa_nose = 2` at every Mach; carry-over only through `smootherstep(1.5, 3.0, M)` (0 at 1.5, 26 % at M = 2, 100 % at 3), none below Mach 1.5.
**Evidence (MEASURED):** the cylinder behind the nose already carries extra lift: M 3-6.3 +0.3..+1.5 per rad over the nose alone (Rep. 1328, up to 10 cal; the slender f_n 7 ogive gains least); M ~ 2: cone-cylinder slope 1.9 -> ~3.1-3.2 (CR-413 Fig. 7i), hybrid-theory total ~2.9-3.0 for the TN 3716 fineness-3 ogive, and 2.4/rad at 2 deg for Cohen's fineness-12 parabolic-nose cylinder (MEASURED CL/alpha 0.085/0.035); M 1.5: 1.9 -> ~2.8 (CR-413 Fig. 7b); M 0.7: +0.55..+0.7 (CR-413) or +0.15 (Moore). The carry-over is one physical effect (Rep. 1328's theory reduces to slender-body only for `M/f_n` -> 0), and the closed form is already coded from M = 1.05 up.
**Recommendation:** weight the Rep. 1328 carry-over by `smootherstep(1.0, 1.4, M)` instead of 1.5-3.0 (full strength from M = 1.4; for slender noses `M/f_n` < 0.4 at M < 2 lies below the 0.4-2 range tested in Rep. 1328 but there the formula's gain is small anyway, ogive f_n 7 at M 3: +0.3; Cohen's 7.5-cal nose: +0.4), and for M < 1.2 add Moore's afterbody increment (Fig. 3: 0 at M <= 0.4, 0.055 / 0.145 / 0.25 / 0.335 at M 0.6 / 0.7 / 0.8 / 1.0, saturating at ~3 cal behind the shoulder, load centroid `l_n + (0.5 -> 0.245) l_a`) joined to the closed form between M 1.0 and 1.2. Also replace the vertex-cone slope `2cos^2 d - 0.08` by Sims Table 2 for half angle > 10 deg and use the nose-alone ogive CP `L - V/A_b` + ~0.3 d for tangent ogives (Rep. 1328 Table II).
**Expected change [INFERENCE from the tabulated data, not run]:** body-alone `CNa` +0.6..+0.9 per rad at M = 2 for a nose + >= 4-cal tube with a fineness-3 to 5 nose (about 2.3 -> ~3.1, +35 %; slender noses gain less), +0.8 at M = 1.5 (zero now), +0.15..+0.7 at M 0.6-1.0 (+7..+30 %); body-alone CP moves aft ~1 cal at M = 2 and by 0.3-1.0 cal in the transonic range for a 3-5-cal ogive with a long tube. The CP of a fin-dominated rocket moves only ~0.05-0.2 cal aft (static margin rises slightly); M >= 3 is unchanged.

### B. Viscous-crossflow centroid
**Now:** `eta Cd_n` magnitude of Jorgensen; load at the planform centroid of each component; whole-vehicle fineness for `eta` (supersonic `eta = 1`).
**Evidence (MEASURED, TN 3716; Moore AP93 Fig 13c/14):** correct total viscous force (mean ratio 1.00-1.4 of Allen's, `eta` ~ 1 at M ~ 2), but the effective crossflow drag ramps from 0 at the apex to 1.5x steady state ~2-3 cal behind the shoulder and decays to ~1.0 by 10 cal; Allen's constant-`Cd_c` centroid is "too far forward".
**Recommendation:** keep `eta Cd_n(M_n, Re_n)` unchanged for the magnitude, but distribute it along the axis with the Perkins-Jorgensen shape `c_dc/c_dc,inf = F(x/l_m)` (table in sec. 2.1, `l_m` = nose length + ~2.5 d) when the crossflow is laminar or `M_n` > 0.5, normalised so the total equals `eta Cd_n A_plan sin^2 a`, and use the centroid of that distribution as `plan_cp` (for transition ahead of the shoulder at `M_n` < 0.5 the measured effective ratio is ~0.7, a magnitude effect that the supercritical `Cd_n(Re_n)` model already represents; the shape is from one fineness-3 ogive body checked against a fineness-5.75 one at M = 1.98 only).
**Expected change [own integration]:** viscous centroid aft by 0.73 d (7 % L) at L/d = 10, 0.44 d (3 % L) at 15, **0.30 d (1.5 % L) at 20**, 0.17 d at 30; CN unchanged; at alpha = 20 deg the body CP therefore moves aft by roughly (viscous fraction ~0.7) x 0.3 = 0.2 cal on a 20-cal rocket body, ~0.5 cal at L/d = 10. Low priority for slender rockets; Moore's cruder alternative is a flat +0.03 L aft shift for alpha >= 10 deg at M < 0.9 and M > 2.5.

### C. Boattail (and flare) normal force and CP
**Now:** boattail `CNa = -2 (1 - (d_B/d)^2)`, Mach-independent, at the slender-body centroid, plus the positive viscous term on its small planform.
**Evidence:** MEASURED (Cohen, M 1.5-2.0): a boattail 2 cal long, `d_B/d` = 0.61 loses ~1.0 per rad at 2 deg (vs 1.27 slender-body) and only ~0.08 in CL at 8 deg (the current Bowshock formula gives ~ -0.19 there: -0.176 potential, the viscous planform term adds only -0.012 relative to the cylinder); Moore's correlation (AP09 Fig. 5): loss = 1.25x (M = 0), 3.2x (M ~ 0.95), 2.0x (M ~ 1.4), 1.0x (M ~ 1.9), 0.85x (M ~ 2.7) of `(1 - (d_B/d)^2)`, equal to the slender-body 2 only near M ~ 1.4; Hoerner: viscosity reduces the afterbody's negative lift, so net body lift stays positive; Moore: hybrid/SOSE boattail loss "too negative" (CP too far forward).
**Recommendation:** replace the constant `-2 (1 - (d_B/d)^2)` by `-K(M) (1 - (d_B/d)^2)` with `K(M)` the AP09 Fig. 5 curve (K = 1.25 at M = 0, rising to 3.2 near M 0.95, 2.0 at M = 1.4, 1.0 at M = 1.9, 0.85 at 2.7 and held at 0.8 beyond), limited by `|CNa|_B <= 1.5 - 0.2 M` (0.5 < M < 1.2; 1.5 below), keep the slender-body sign, put the boattail CP at `l - C l_B` (end of body minus `C` boattail lengths) with Moore's `C` (0.75 for l_B <= 1 cal; 0.85 for l_B > 2 cal at M < 0.5; `0.993 - 0.286 M` for l_B > 2 cal, 0.5 < M < 1.2; interpolation of eq. 2A in between), and keep the viscous planform lift on it.
**Expected change [INFERENCE]:** for a 1-cal boattail with `d_B/d` = 0.7 (`1 - 0.49` = 0.51): at M >= 2 the loss drops from -1.02 to ~ -0.45 per rad; at M ~ 0.9 the loss becomes ~ -1.3 (limited by eq. 2B, about 30 % larger than now); at M = 0.3 it falls to ~ -0.64. The body CP moves aft by 0.1-0.3 cal at M >= 2 on boattailed rockets and forward by a similar amount near M 0.8-1.0. (The mid-range numbers rest on one correlation (Moore, primary data [UNVERIFIED]) and one measured set (Cohen); treat as +-40 %.)

## 9. Verification status of the main sources

Opened and read (text/figures): NACA TR 1048, TN 2044, TN 3716, TN 3349, TN 2744 (summary), TN 2236, Rep. 1328 (incl. Tables I-II), NASA TN D-7228, D-6996, TR R-474, SP-3007 (Table 2), CR-413 (figs 7, summary), TM X-3128 (abstract), RM E51C06, Hoerner & Borst ch. XIX, NSWCDD/TR-93/91, TR-98/1, API-08/03, Missile DATCOM 1997/2011 manuals, NSRDC Rep. 3645, NPS thesis ADA225403, Muraca TN D-3283 (abstract/boattail text).
Existence checked only via NTRS record/search/citation in an opened report: Munk TR 184, Jones TR 835, Ferri TR 1045, Van Dyke TR 1081/TN 2200/TN 4281, TN 3715, RM A9I26, Eggers & Savin TN 2579 and TR 1249, Jernell TM X-1658, Landrum TM X-3558, ESDU 87033, Moore 2000 book, Moore & Moore JSR 2008, Tsien 1938, Ward 1949, Kelly 1954, NWL TR-2976, DATCOM 4.2.1 (not opened).
Not found: NACA RM A50L07 on NTRS; a Van Dyke "TR 1274 / TR R-47" lift paper; Nielsen *Missile Aerodynamics* full text (borrow-only).

---------------------------------------------------------------------------------------------------------------------------------

# Part 2: Fins alone (exposed panels): normal force and centre of pressure, Mach 0-5 (slice report LiftFins)

Scope: the "wing alone" (exposed panels joined at the root) of a trapezoidal rocket fin. Body-fin interference (K_W(B), K_B(W), NACA Rep. 1307 charts 1-9) is the parent's. Labels: **MEASURED** (wind tunnel / flight), **MODEL OUTPUT** (theory, CFD, my own scripts), `[INFERENCE]` (my reasoning, unobserved), `[UNVERIFIED]` (source not opened or not retrievable). Chart/plot readings are mine from scans: uncertainty stated where used.
Symbols: `s` exposed semispan, `A_f` one-fin area, `AR = 2 s^2/A_f` (aspect ratio of the joined pair, = Bowshock `ar`), `c_r, c_t` root/tip chord, `Lambda_LE, Lambda_c/2` leading-edge / half-chord sweep, `lambda = c_t/c_r`, `beta = sqrt(|1-M^2|)`, `CL_alpha` per rad on the pair area, `CN_alpha(fin)` per rad on `A_ref`.
My scratch scripts (not in the repo): `/tmp/aero-research/fins/{vlm2.py,cmp_cp.py,shock.py,bscp.py}`; downloaded sources `/tmp/aero-research/fins/ntrs*.pdf|txt`, DATCOM text `/tmp/aero-research/fins/ia_DTIC_ADB072483.clean.txt`.

## 0. What Bowshock does now (read from `aero/fin_lift.rs`, `aero/wing_theory.rs`, `tube_fins.rs`, `docs/aero-references.md`)

| Regime | Normal force slope | CP |
|---|---|---|
| M <= 0.9 | `CN_a(fin) = K_fb * 2 pi s^2 /(1 + sqrt(1 + (1-M^2) q^2)) / A_ref`, `q = s^2/(A_f cos Lambda_mid)` (Barrowman/Niskanen form of Diederich; `eta = 1`), `K_fb = 1+tau`, `tau = r/(r+s)` | quarter-MAC to M=0.5, then Niskanen's quintic in M (to M=2) toward the Fleeman rule `(AR*beta - 0.67)/(2 AR*beta - 1)` on the MAC (bridge to quarter chord below `AR*beta = 0.84`); evaluated with `AR`, `x2 = AR*sqrt(3)` |
| 0.9 < M < 1.05 | quartic through value and slope of both ends, zero curvature at 0.9 | smootherstep (0.9..1.05) from the subsonic value to the supersonic one; load share fin/body smootherstep |
| M >= 1.05 | `CL_alpha(M) A_f K_W(B)+w K_B(W)` from a Mach-box solution of linear theory for the joined panels (exact planform, tip/root/sonic-edge effects, Richardson 12/24 boxes, claims <1 % vs closed forms for supersonic edges, <=3 % near sonic LE) | centroid of the Mach-box chordwise loading |
| alpha | `CN = CN_a alpha (1 + smooth(1.2,1.7,M) (K3/K1) alpha^2)`, Busemann third order, `K3/K1` evaluated at `clamp(M,1.5,4.9)`, alpha clamped to 20 deg (stall) | unchanged with alpha |

Thickness, section shape, leading-edge radius and Reynolds number do not enter the fin lift or CP at all (only drag).

---
## 1. Subsonic (M < ~0.8-0.9): lift slope and CP

### 1.1 Diederich plan-form parameter
- Citation: F. W. Diederich, *A Plan-Form Parameter for Correlating Certain Aerodynamic Characteristics of Swept Wings*, NACA TN 2335, April 1951. URL: https://ntrs.nasa.gov/citations/19930082969 (opened, read in full).
- Equations: plan-form parameter `F = A/(eta cos Lambda)`, `eta = c_l,alpha/(2 pi)` of the section normal to the sweep line at `M cos Lambda` (Summary and eq. 8 verified). His eq. 12/13 (finite-span lift slope, OCR garbled, not transcribed) reduce, with `eta = 1` and the Lowry-Polhamus statement "an expression which gives identical results is derived in reference 12", to `CL_alpha = 2 pi A /(2 + sqrt(4 + (A/cos Lambda)^2))` incompressible (eq. A6 below with `a0 = 2 pi`). Compressibility by the 3-D Glauert-Prandtl rule on the fictitious wing (all x stretched by `1/beta`, same alpha, forces scaled): the section slope enters at `M cos Lambda`.
- Validity: incompressible lifting-line + elliptic-wing lifting-surface correction; exact limits `A -> infinity` (lifting line) and `A -> 0` (`CL_alpha -> pi A/2`, Jones). "Unswept and sweptback wings with taper ratios from 1:5 to 1:1.5" (read from the scan, p. 10); not for sweepforward, `lambda > 1`, or strongly non-elliptic loading; "restricted to subsonic Mach numbers preferably not too near 1", "must be used with caution for high alpha, thick wings, and at M near 1" (p. 11).
- Accuracy: no tabulated error; his Fig. 1 shows lifting-surface results of many plan forms collapsing on one line of `CL_alpha/(c_l,alpha cos Lambda)` vs `F`, with wind-tunnel points (M ~ 0.7) on it.
- Use for rockets: rocket fins are `A ~ 0.5-3`, `lambda 0.2-1`, swept: inside the validity range.

### 1.2 Lowry-Polhamus (Helmbold + sweep + Prandtl-Glauert) and USAF DATCOM 4.1.3.2
- Citation: J. G. Lowry, E. C. Polhamus, *A Method for Predicting Lift Increments Due to Flap Deflection at Low Angles of Attack in Incompressible Flow*, NACA TN 3911, 1957 (appendix: lift-curve slope through the subsonic range). URL: https://ntrs.nasa.gov/citations/19930084818 (opened). Helmbold: H. B. Helmbold, *Der unverwundene Ellipsenfluegel als tragende Flaeche*, Jahrb. 1942 d. Deutschen Luftfahrtforschung, I 111-113 [UNVERIFIED, cited by TN 2335 and TN 3911].
- Equations (TN 3911 eq. A6, A5; verified on the page images): incompressible `CL_alpha = a0 A /( a0/pi + sqrt((a0/pi)^2 + (A/cos Lambda_c/2)^2) )` (per rad; they print it per degree with 1/57.3), with the **half-chord** sweep so that taper drops out ("effects of taper ... essentially eliminated", their Fig. 9, Weissinger 15-point results for A = 1.5 and 3). Compressible (a0 -> a0/sqrt(1-M^2 cos^2 Lambda), equivalent to the fictitious-wing rule): `CL_alpha = 2 pi A /(2 + sqrt(4 + A^2 (beta^2 + tan^2 Lambda_c/2)/k^2))`, `k = c_l,alpha(M)/(2 pi/beta)`, `beta^2 = 1 - M^2`. DATCOM 4.1.3.2 Method 1 is exactly this (Fig. 4.1.3.2-49 plots it; the DATCOM sample problems evaluate `[beta^2 + tan^2 Lambda_c/2]^(1/2)`).
- Validity: `A` any, `lambda` any (via half-chord sweep), subsonic below the force-break Mach number (DATCOM: M <= 0.6 for the charts, higher for thin swept wings), thin sections.
- Reported accuracy: "equation (A7) ... in excellent agreement" with lifting-surface solutions (Krienes elliptic wing, Falkner, Dickson, Swanson) in their Fig. 10 over a wide range of plan forms; "somewhat more accurate at low aspect ratios than" Polhamus TN 1862. No percentage given.
- Difference from Bowshock/Barrowman: the swept term is `A^2 (beta^2 + tan^2 Lambda)` here but `A^2 beta^2 (1 + tan^2 Lambda)` in Barrowman's `q = s^2/(A_f cos Lambda)` with `beta`. They coincide at M = 0 and for unswept fins. Numbers in 1.4.

### 1.3 Barrowman 1967 (what Bowshock follows)
- Citation: J. S. Barrowman, *The Practical Calculation of the Aerodynamic Characteristics of Slender Finned Vehicles*, M.S. thesis, Catholic University of America, 1967 (= NASA/TM-2001-209983). URL: https://ntrs.nasa.gov/citations/20010047838. Local copy read: `/tmp/aero-research/src/friction_barrowman.txt` (OCR, equations partly garbled; eq. 3-1..3-6 and App. A read).
- Equations (eq. 3-1..3-6, OCR garbled so not transcribed digit-for-digit): Diederich with Goethert's rule, `F_D = A_R beta/cos Gamma_c` with `Gamma_c` the mid-chord sweep, giving the form Bowshock uses (section 0: `2 pi s^2/(A_ref (1 + sqrt(1 + beta^2 q^2)))`, checked against eq. A6 at M = 0). Eq. 3-27/3-30 CP at quarter MAC subsonically; supersonic CP and CN_alpha from App. A. Note the swept term is `beta^2 q^2` (sweep not Mach-corrected), unlike A5/DATCOM.
- Validity stated: "No attempt is made to analyze the transonic region" (sect. 1); comparison with Aerobee 350 wind-tunnel data M = 2-8 only; "lack of subsonic experimental data prevents any concrete conclusions" at subsonic speeds.
- Reported accuracy (whole vehicle, supersonic): CN_alpha max deviation 7.83 %, CP 1.18 %, wind-tunnel accuracy "about 6 %"; conclusions: roll forcing, roll damping, CN_alpha "well within 10 %" M 2-8. Subsonic: none reported.

### 1.4 Lifting-surface methods, and my own check (MODEL OUTPUT)
- Weissinger: J. Weissinger, *The Lift Distribution of Swept-Back Wings*, NACA TM 1120 (1947), https://ntrs.nasa.gov/citations/20030064148 (exists per search, not read; used by TN 2335 Fig. 1 and TN 3911). DeYoung & Harper, *Theoretical Symmetric Span Loading at Subsonic Speeds for Wings Having Arbitrary Plan Form*, NACA Rep. 921 (1948), https://ntrs.nasa.gov/citations/19930091985 (downloaded; basis of Rep. 1307 chart 11 and DATCOM CP charts). Multhopp, *Methods for Calculating the Lift Distribution of Wings (Subsonic Lifting-Surface Theory)*, ARC R&M 2884 [UNVERIFIED, DATCOM ref. 1; AFWAL-TR-81-3130 says "highly accurate ... difficult to apply", automated by F. G. Moore for low-AR panels].
- Compressible wing: Glauert/Goethert rule: `CL_alpha(M, wing) = CL_alpha,inc(fictitious wing, x/beta)` on the fictitious area `S/beta` (forces equal), `x_ac = beta x_ac,fict`.
- **My vortex-lattice check** (planar horseshoe VLM, 8-12 chordwise x 16-20 spanwise panels per semispan, bound vortex at c/4, collocation at 3c/4, Prandtl-Glauert by x-stretching; own implementation of the textbook method, converged to 1.4 % in `CL_alpha` and 0.003 m in `x_ac` going 8x16 -> 16x32). Validation against MEASURED rectangular wings (Nelson & McDevitt, sect. 2.4, M = 0.4): `CL_alpha` AR 2: VLM 0.0444/deg vs measured 0.043-0.048/deg (63A002..10); AR 1: 0.0264 vs 0.022-0.030; `x_ac` AR 2: VLM 0.212 c vs measured ~0.21 c; AR 1: VLM 0.171 c vs ~0.15 c (measured from `x_ac = 0.25 c - dCm/dCL`).
- `CL_alpha` (per rad on pair area), VLM-PG vs Barrowman/Bowshock form (B) vs DATCOM/Lowry form (L); fins: Estes-like (c_r .10, c_t .05, s .06, LE offset .05), HPR (.30,.10,.15,.20), "clipped delta" (.20,.04,.08,.14), "high-sweep" (.2,.02,.05,.17):

| fin (AR, cos Lc/2) | M | VLM | B | L |
|---|---|---|---|---|
| rect AR2 (2, 1) | 0 / 0.9 | 2.53 / 3.06 | +2.8 % / -1.7 % | same |
| rect AR1 (1, 1) | 0 / 0.9 | 1.50 / 1.60 | -1.2 % / -3.0 % | same |
| Estes-like (1.6, .92) | 0 / 0.9 | 2.17 / 2.49 | -0.5 % / -2.3 % | -0.5 % / -4.2 % |
| HPR (1.5, .83) | 0 / 0.5 / 0.9 | 2.04 / 2.11 / 2.32 | -1.8 / -1.6 / -2.2 % | -1.8 / -2.7 / -6.2 % |
| clipped delta (1.33, .80) | 0 / 0.9 | 1.85 / 2.07 | -1.8 / -2.1 % | -1.8 / -6.3 % |
| high-sweep (0.91, .53) | 0 / 0.9 | 1.31 / 1.42 | -6.1 / -3.0 % | -6.1 / -10.9 % |
| trapezoid AR 3.1 | 0 / 0.9 | 3.32 / 4.40 | +2.3 / +0.3 % | +2.3 / -1.4 % |

  Finding: Bowshock's form (B) stays within about -3 % / +3 % of the Prandtl-Glauert lifting surface for AR 0.9-3.1 (-6 % at M=0, high-sweep low-AR); the DATCOM compressible sweep term (L) is lower by up to 6-11 % at M=0.9 for swept low-AR fins. `[INFERENCE]` which of B/L tracks reality at M 0.8-0.9 is not settled by data I have (no measured swept-fin slopes at 0.8-0.9 opened); both are theory.

### 1.5 Polhamus leading-edge-suction analogy (low AR, high alpha, subsonic)
- Citation: E. C. Polhamus, *A Concept of the Vortex Lift of Sharp-Edge Delta Wings Based on a Leading-Edge-Suction Analogy*, NASA TN D-3767, Dec. 1966. URL: https://ntrs.nasa.gov/citations/19670003842 (opened). Extension to other plan forms: Polhamus, *Predictions of Vortex-Lift Characteristics by a Leading-Edge Suction Analogy*, J. Aircraft 8(4), 1971 (NTRS 19710044154, 19700034491: records exist, no PDF; [UNVERIFIED] content).
- Equations (eq. 4-10, read): `CN_p = K_p sin a cos a` (potential, no LE suction), `K_p` = small-alpha lift slope from lifting-surface theory; vortex term `CN_v = C_S`, `C_T = (K_p - K_p^2 K_i) sin^2 a`, `C_S = C_T / cos Lambda_LE` (suction normal to the edge; `K_i = dCDi/dCL^2`); `CL = K_p sin a cos^2 a + K_v sin^2 a cos a` with `K_v = (K_p - K_p^2 K_i)/cos Lambda_LE` `[my reading of garbled eq. 6-11; verify before coding]`.
- Validity: sharp-edge **delta** wings, low subsonic speed, alpha to 20 deg or more, flow reattached on the upper surface; "a rigorous theoretical proof ... has not been established", "required before use for other planforms"; paper predicts vortex lift falls with Mach and vanishes when the Mach line coincides with the leading edge.
- Accuracy: "excellent prediction" for the delta wings in his figures (no percentage). Relevant to Bowshock only for tumbling/high-alpha subsonic descent of very low-AR swept fins; at supersonic speed see 4.4.

### 1.6 Subsonic fin CP
- DATCOM 4.1.4.2-A (USAF Stability and Control DATCOM, 1978 rev., DTIC ADB072483, https://archive.org/details/DTIC_ADB072483; text read): aerodynamic-centre charts Fig. 4.1.4.2-26a-f, `x_ac/c_r` vs `A tan Lambda_LE`, `beta/tan Lambda_LE`, `lambda`: "basically that of" its Reference 2 (V. Holmboe, SAAB TN 27, 1954, charts of the a.c. for a large family of tapered wings [UNVERIFIED, not opened]; ~150 experimental points from 40 reports faired between the slender-wing (A -> 0) and lifting-line (A -> infinity) limits), Mach effect by Prandtl-Glauert; applicable only `M < 0.6` ("Beyond M = 0.6 the a.c. location tends to become dependent on wing profile thickness"; thickness effect small for swept t/c < 0.04). "In the linear lift range, the locations of the CP and the AC are the same for symmetrical profiles." High-AR wings: "at or near the MAC quarter-chord point". Reynolds effect: for A = 3, 3 % biconvex the a.c. varied by up to 8 % c_r between Re 2.4e6 and 8e6. Low-AR delta (A <= 2.55, Lambda_LE 63-80 deg, thick, M = 0.2) Method 2 (Crosthwait & Seath, FDL-TDR-64-103) [UNVERIFIED]. Sample: clipped delta predicted 0.697 vs 0.688 measured (Ref. 22).
- NACA Rep. 1307 (opened, `/tmp/aero-research/pdf/naca1307.txt`, chart 11 p. 62): wing-alone `x_cp/c_r` vs `beta A` from DeYoung-Harper lifting-line, TE-unswept family (c): rectangle 0.25 c_r for `beta A >= 2`, falling to ~0.12 at `beta A = 0.5` and 0 as `beta A -> 0`; `lambda = 1/2`: 0.41 (`beta A >= 1.5`, 0.34 at 0); `lambda = 0`: ~0.55 (0.66 at 0) (read from scan, +-0.02). Slender-wing limit (Rep. 1307): rectangle all lift at the leading edge; strip theory gives mid-chord only at high AR.
- **Bowshock quarter-MAC vs PG-VLM (MODEL OUTPUT)**, fraction of MAC from the MAC leading edge (Bowshock = `fin_cp_fraction(M, AR)`, my transcription in `bscp.py`):

| fin | M=0 | M=0.5 | M=0.7 | M=0.9 |
|---|---|---|---|---|
| rect AR2: VLM / Bowshock | .212/.250 | .205/.250 | .194/.277 | .160/.332 |
| rect AR1 | .171/.250 | .160/.250 | .144/.267 | .105/.302 |
| Estes-like | .217/.250 | .214/.250 | .208/.275 | .194/.326 |
| HPR | .258/.250 | .258/.250 | .258/.274 | .257/.324 |
| HPR swept | .249/.250 | .248/.250 | .246/.271 | .240/.314 |
| clipped delta | .292/.250 | .294/.250 | .296/.273 | .298/.319 |
| high-sweep | .366/.250 | .371/.250 | .376/.264 | .385/.294 |

  MEASURED cross-check (Nelson & McDevitt, M = 0.4 -> 0.9): rectangular AR 2 and AR 1 wings move their AC **forward** (dCm/dCL about +0.04 -> +0.10..+0.15 for AR 2, +0.10 -> +0.2..+0.3 for AR 1, about 0.25 c; AC = 0.25 c - dCm/dCL), the opposite of Bowshock's aft drift. For TE-unswept trapezoids (typical rocket fin) the lattice AC is almost Mach independent up to M = 0.9.

### 1.7 Recommendation (subsonic)
**Keep Diederich/Barrowman `CN_alpha`** (within -3 %..+3 % of PG lifting-surface for AR 0.9-3, MODEL vs MODEL; matches the MEASURED rect AR 1-2 slopes at M 0.4 to within the scatter of the data). **Replace the CP**: for M <= 0.9 use the aerodynamic centre of a Prandtl-Glauert lifting-surface solution (planar VLM, ~100 lines, 8x16 panels, <1 ms; or DeYoung-Harper chart 11 / DATCOM Fig. 4.1.4.2-26) instead of "quarter MAC then Niskanen's aft drift". Expected change: M <= 0.5: CP moves by `-0.04..-0.13` MAC for rectangular/low-AR fins and `+0.04..+0.12` MAC for highly swept (clipped-delta-like) fins, ~0 for moderately swept trapezoids (HPR, Estes-like: `-0.03`..`+0.01`); M = 0.9: fin CP forward by `0.02-0.20` MAC (`0.07-0.13` for the HPR/Estes-like trapezoids, `0.17-0.20` for rectangles; aft drift removed). Rocket-level effect `[INFERENCE]`: `Delta x_cp ~ Delta * MAC * (fin share of CN_alpha)`, i.e. a few mm on a 0.5 m model rocket, 0.1-0.3 caliber at most. Thin fins and bluntness: DATCOM 4.1.1.2 section slope `c_l,alpha = 2 pi + 4.7 (t/c)(1 + 0.00375 phi_TE)` per rad (OCR of the printed formula; phi_TE trailing-edge angle in deg) before a viscous loss (DATCOM: of order 15 % for thin wings at Re ~ 1e6, OCR garbled); Bowshock's `eta = 1` is thus within a few percent for t/c < 0.06 `[INFERENCE]` (Nelson-McDevitt AR 2 slopes at M = 0.4 sit at 0.043-0.048/deg for t/c = 10 %..2 % against 0.0444 from theory: no visible thickness loss).

---
## 2. Transonic (M 0.8-1.2)

### 2.1 Theory
- Slender-wing / sonic linearised theory. R. T. Jones, *Properties of Low-Aspect-Ratio Pointed Wings at Speeds Below and Above the Speed of Sound*, NACA Rep. 835 (= TN 1032), 1946, https://ntrs.nasa.gov/citations/19930084600 (opened): `CL_alpha = pi A/2` for any plan form as `beta A -> 0`, valid at **all** Mach numbers for small A and exactly at M = 1.
- Heaslet, Lomax, Spreiter, *Linearized Compressible-Flow Theory for Sonic Flight Speeds*, NACA Rep. 956 (1950), https://ntrs.nasa.gov/citations/19930090934 (opened): linear theory is consistent at `M = 1` for lifting surfaces (and unsteady 2-D); the supersonic triangular wing gives the same `CL_alpha` at sonic speed as the subsonic elliptic wing (Robinson & Young [UNVERIFIED]).
- Spreiter, *On the Application of Transonic Similarity Rules to Wings of Finite Span*, NACA Rep. 1153 (1953), https://ntrs.nasa.gov/citations/19930090973 (opened): similarity `CL/(t/c)^(2/3)...` vs `A (t/c)^(1/3)`; his stated item (c): "Linear theory is valid at all Mach numbers, except possibly very near unity, for wings of small aspect ratio"; slender-wing theory applies at M = 1 "to exactly the same extent as linear theory".
- Spreiter & Alksne, NACA TN 3970 (1957) (2-D airfoils, https://ntrs.nasa.gov/citations/19930084679) and NASA TR R-2 (1959) (slender **bodies**, https://ntrs.nasa.gov/citations/19980227201): opened, not wing methods; the nonlinear transonic small-disturbance theory is not usable for a fin design code. Lomax-Byrd (slender wing-tail-body) and Kuechemann (*The Aerodynamic Design of Aircraft*) [UNVERIFIED, not opened].
- At M = 1, Diederich/Barrowman gives exactly `CL_alpha = pi A/2` for any A (radicand term vanishes): the slender-wing value, exact only for `A -> 0`. For the rectangular AR 2 and AR 1 wings below this is within the measured scatter.

### 2.2 DATCOM transonic procedure (4.1.3.2-B, 4.1.4.2-B; text read)
- Straight-tapered wings, `alpha ~ 0`, symmetric conventional sections: (1) force-break Mach number `M_fb` from Fig. 4.1.3.2-53a (zero sweep) with sweep correction Fig. 53b; (2) theoretical slope at `M_fb` by 1.2; (3) real slope at `M_fb` = theory x ratio from Fig. 54a; (4) minimum slope at `M_a = M_fb + 0.07` as ratio `a/c` (Fig. 54b), `M_b = M_fb + 0.14` slope `b/c` (Fig. 54c); (5) slope at M = 0.6 by the subsonic method, at M = 1.4 by the supersonic charts; (6) "complete transonic lift-curve slope ... fairing a curve through the points". Type "A" wings (thick, unswept, high AR) show a deep dip after `M_fb`; "For very thin wings and for wings of very low aspect ratio these transonic nonlinearities do not exist" (type "B"). Basis: Polhamus & King RM L51C26 (AR 4-8, 45 deg), Emerson TN 3671, Nelson & McDevitt RM A51A12, Turner RM L50H11 and others (DATCOM refs 19, 47-51). Charts for `alpha = 0` only. Wall interference: "questionable accuracy" of tunnel data (Spreiter's review).
- Transonic AC (4.1.4.2-B): charts Fig. 4.1.4.2-30a-d in the Spreiter-Oswatitsch-style similarity variables `V = (M^2 - 1)/(t/c)^(2/3)` and `A (t/c)^(1/3)` at `V = -2, -1, 0, 1`; anchors at M = 0.6 and 1.4; for t/c > 7 % an additional forward bucket (Fig. 4.1.4.2-33, sample: `-0.19 c_r` at `M_fb + 0.07 = 0.95`); "as the angle of attack is increased, the bucket near Mach 1 disappears". `x_ac` at 0.6 and 1.4 come from the subsonic/supersonic charts. Charts are images; values not extracted.
- Reported accuracy: DATCOM Table 4.1.3.2-B compares calculated vs test slopes (table not recovered from the OCR). AFWAL-TR-81-3130 (Development Feasibility of Missile DATCOM, DTIC ADA127378, https://archive.org/details/DTIC_ADA127378): "Transonic Normal Force - Only empirical curve-fits are available"; RAS Data Sheet S.01.03.04 supersonic values "within +-10 %", subsonic accuracy "not available", "transonic fairings are suggested and not experimentally verified"; "lack of methods in the range 0.6 < M < 1.4" for the alpha nonlinearity.

### 2.3 Missile DATCOM (what is actually in the manual I have)
- Manual: Rosema, Doyle, Auman, Underwood, Blake, *Missile DATCOM User's Manual, 2011 Revision*, AFRL-RB-WP-TR-2011-3071, DTIC ADA548461 (local text `/tmp/aero-research/src/mdatcom11.clean.txt`). Table 31 (fin alone): potential CN, subsonic (M < 0.8) USAF DATCOM 4.1.3.2; transonic (0.8 < M < 1.4): AIAA-2007-3937 (C. Rosema, M. Underwood, L. Auman, *Recent Fin Related Improvements for Missile DATCOM*, AIAA 2007-3937; abstract only seen: strip + shock-expansion fin CP, very low AR fins, partial-span flaps; hinge-moment agreement "at zero roll between M = 1.3 and 3.7, but not at transonic speeds"; DOI 10.2514/6.2007-3937) and "RAS Data Sheets"; supersonic (M > 1.4): DATCOM 4.1.3.2 charts (via AIAA-2007-3937 for low AR); viscous (nonlinear) CN: DATCOM 4.1.3.3; XCP at alpha = 0: DATCOM 4.1.4.2 (positive AR) / AFWAL-TR-84-3084 (negative AR); XCP vs alpha: AIAA-2007-3937; wave drag zero below M = 1.05 and linearly faired to 1.4. The 1998 manual (AFRL-VA-WP-TR-1998-3009, W. B. Blake, DTIC ADA344707; text opened, no method detail beyond the tables) lists the same DATCOM sources. I could not open AIAA 2007-3937 itself [UNVERIFIED beyond the abstract].
- So "Missile DATCOM's transonic fin method" = the DATCOM fairing above plus RAS fairing; it is an empirical curve, not a theory.

### 2.4 MEASURED transonic fin-like data
- **Nelson & McDevitt**, *The Transonic Characteristics of 17 Rectangular, Symmetrical Wing Models of Varying Aspect Ratio and Thickness*, NACA RM A51A12 (1951), https://ntrs.nasa.gov/citations/19930086595 (opened; figures only, no tables: plots CL(alpha), CD, Cm vs alpha, slopes vs M, Figs. 8-16). Ames 16-ft transonic bump, M = 0.4-1.1, Re 1.25-2.05e6, AR 6/4/2/1 (tips cut from the AR 6 wings), NACA 63A002..010; strain-gauge balance; slopes at zero lift. MEASURED; bump flow-field gradients and fence interference (their text). Values read from Figs. 14 and 16 (+-0.002/deg, +-0.02 in dCm/dCL):

| AR | CL_alpha /deg M=0.4-0.7 | at M=0.9 | peak (M) | M=1.1 | x_ac/c (ref .25c, = .25 - dCm/dCL) |
|---|---|---|---|---|---|
| 2, thin 2-6 % | .043-.048 | .050-.056 | .055-.063 (1.0-1.05) | .052-.057 (10 %: .048) | .21 (M .4), .08-.15 (.9), .25 (1.0), .28-.30 (1.05-1.1) |
| 1, thin 2-6 % | .022-.030 | .024-.030 | .025-.031 (1.0) | .020-.028 | .13-.18 (M .4), 0-.05 (.9), -.03..+.10 (1.0), .06-.08 (1.1) |
| 4 (2-10 %) | .063-.069 | .05 (10 %) .08 (8 %) .095-.10 (<=6 %) | .100-.107 (.93, 2-4 %) | .065-.085 | dCm/dCL +.05 -> -.1 at 1.0 |
| 6 (6-10 %) | .077 | .065 (10 %) to .14 (6 %) | .14 (.89, 6 %) | .065-.09 | ~+.03 -> -.1 at 1.0 |

  Theory: Diederich at M = 0.4 / 0.9 for rect AR 2: 0.0465 / 0.0524 per deg; AR 1: 0.0261 / 0.0271; slender `pi A/2`: 0.0548 (AR 2), 0.0274 (AR 1) per deg. So at AR 1-2 the transonic bulge is small (`CL_alpha(M=1)/CL_alpha(M=0.4)` ~ 1.15-1.35 for AR 2, ~1.0-1.1 for AR 1) and the slender-wing/Diederich values predict it; only AR >= 4 shows the 50 % bulge and dip.
- Others (not opened): Emerson, NACA TN 3671 (1956), https://ntrs.nasa.gov/citations/19930084950 (clipped-tip triangular wings, transonic bump; PDF in NTRS is damaged, `[UNVERIFIED]`); Turner, NACA RM L50H11 (maximum lift AR 4 wings at transonic speed), https://ntrs.nasa.gov/citations/19930086302; Polhamus & King RM L51C26.

### 2.5 Bowshock's transonic band against this
Bowshock `CN_alpha` at 0.9 = Diederich (matches the measured AR 1-2 values: 0.0524 and 0.0271 per deg against 0.050-0.056 and 0.024-0.030), at 1.05 = Mach-box linear theory (low `beta A`, same family as `pi A/2` [INFERENCE; I did not run the solver]), quartic between: for AR 1-2 that is inside the measured 0.9-1.1 spread (+-10 %). For `AR >= 4` it would miss the transonic hump/dip (+-30-50 %) but such fins are rare on rockets. Bowshock's CP: 0.30-0.33 MAC at 0.9 (aft drift) smoothstepped to the linear-theory loading centroid at 1.05, whereas the MEASURED AC of rect AR 1-2 has gone forward by 0.06-0.15 c by M = 0.9 and returns aft to 0.25-0.30 c by M = 1.0-1.1 (AR 2); for AR 1 it stays at 0-0.1 c through M = 1.1.

### 2.6 Recommendation (transonic band 0.8-1.2)
Keep the quartic/Mach-box `CN_alpha` bridge (agrees with MEASURED AR 1-2 within +-10 %). Replace the CP bridge: anchor at M = 0.9 on the lifting-surface AC (1.7), anchor at M = 1.0 on the **slender-wing CP**, `x_cp = integral x d(s^2) / s_max^2` over the local semispan `s(x)` (for TE-unswept trapezoid: `2/3 x_tipLE`; check: HPR fin `0.444 c_r` vs PG-VLM 0.463 c_r at M 0.9, Estes-like `0.333` vs `0.372`, MODEL vs MODEL), anchor at 1.05-1.1 on the Mach-box centroid, and interpolate piecewise (smootherstep each) instead of a single 0.9-1.05 step from an aft-drifted value. Expected change `[INFERENCE]`: fin CP shifts forward by 0.05-0.15 MAC across M 0.8-1.0 relative to now (rectangular/low-AR fins most, moderately swept trapezoids by ~0.07-0.13 at 0.9 only because the aft drift is removed), and the transition is no longer pinned to a sub-1.05 jump; `CN_alpha` change < 10 % for AR <= 2.

---
## 3. Supersonic (M >= 1.2): linear theory, CP, thickness

### 3.1 Linear theory (what Bowshock uses)
- Ackeret infinite wing `CL_alpha = 4/beta`. Finite span, supersonic edges (strip + tip Mach cones): rectangle `CL_alpha = (4/beta)(1 - 1/(2 beta A))`, `beta A >= 1`; CP `x/c = (3 beta A - 2)/(6 beta A - 3)` for `beta A > 1` (NACA Rep. 1307 eq. 63, read: "3 beta A - 2 / 6 beta A - 3"): this is **identical to the Fleeman rule** `(AR beta - 0.67)/(2 AR beta - 1)` used by Niskanen/Bowshock (0.67 ~ 2/3), i.e. the rectangular-wing result applied to the MAC of any planform. Below `beta A = 1` negative tip loads move the CP toward the leading edge (Rep. 1307).
- Delta/triangular (Lagerstrom, Jones; as in `wing_theory.rs` docs and Hill's text): `m = beta/tan Lambda_LE`; supersonic LE (`m >= 1`) `CL_alpha = 4/beta`; subsonic LE `CL_alpha = 2 pi cot Lambda_LE / E'(m)` = `(pi A/2)/E(k)`, `k = sqrt(1 - m^2)`, `E` the normalised complete elliptic integral of the 2nd kind; CP at 2/3 c_r for conical flow `[INFERENCE: standard result, not re-derived here]`.
- Trapezoids: **F. S. Malvestuto, K. Margolis, H. S. Ribner**, *Theoretical Lift and Damping in Roll of Thin Sweptback Wings of Arbitrary Taper and Sweep at Supersonic Speeds. Subsonic Leading Edges and Supersonic Trailing Edges*, NACA TN 1860 (1949) = Rep. 970 (1950), https://ntrs.nasa.gov/citations/19930082532 (opened); **S. M. Harmon, I. Jeffreys**, *... Supersonic Leading and Trailing Edges*, NACA TN 2114 (1950), https://ntrs.nasa.gov/citations/19930082815 (opened): closed forms for the surface potential and pressure, tip Mach-cone interactions, lift and rolling moment. H. Lomax, M. A. Heaslet, F. B. Fuller, L. Sluder, *Two- and Three-Dimensional Unsteady Lift Problems in High-Speed Flight*, NACA Rep. 1077 (1952), https://ntrs.nasa.gov/citations/19930092122 (opened): the Mach-box method (box counting is the origin of Bowshock's solver). Other regions DATCOM used: Lapin Douglas SM-13480 (supersonic LE and TE with tip-root interaction), Cohen TR 1050 (LE behind the Mach line), Mangler R&M 2888 / Mirels TN 3105 (slender, sonic) [UNVERIFIED].
- Validity: thin flat plate, attached shocks, `beta` above ~0.3, `beta^2 A` not too small; the same assumptions as Bowshock's comment block. DATCOM 4.1.3.2-C: charts Fig. 4.1.3.2-56a-g (`CN_alpha/A` vs `beta A`, `tan Lambda_LE/beta`, `lambda`) "should be used for M > 1.4"; "theoretical results are based on linear theory with the exception of the region `A beta < 1/4` which is based on slender-wing theory".
- Accuracy: DATCOM: "normal-force-curve slope ... adequately predicted by theoretical calculations except where the effects of thickness become important"; RAS sheet values within +-10 % (AFWAL-TR-81-3130). MEASURED NASA TP-1889 rect AR 1, M = 2.16: linear `(4/beta)(1 - 1/(2 beta A)) = 1.544` per rad gives `CN(5 deg) = 0.135`; measured (read from Fig. 10) 0.135 (+-0.01) and 0.30 vs 0.27 at 10 deg. Barrowman's strip+tip-cone (factor 1/2 on Cp inside the cone, CP of each part at its midpoint, App. A eq. 36-40) is the same approximation as the rectangular closed form for streamwise tips.
- Bowshock's Mach-box solver implements the NACA 1077 boundary-value problem exactly for any trapezoid, so it is *better* than the strip formula; I did not re-run it (no cargo). `[INFERENCE]`: its stated 1-3 % vs closed forms is adequate relative to the 5-10 % scatter of the data.

### 3.2 Supersonic CP
- Rep. 1307 chart 10 (opened, p. 61): wing-alone `x_cp/c_r` vs `beta A` for `lambda = 0, 1/2, 1` with (a) no LE sweep, (b) no mid-chord sweep, (c) no TE sweep (rocket fins: (c)); rectangle (c, lambda=1) 0.45-0.5 for `beta A >= 2`, -> 0 at `beta A = 0`; `lambda = 1/2` ~0.55-0.6 for `beta A >= 3` (read from scan, +-0.03), extrapolated to slender-wing values below `beta A = 1`. DATCOM Fig. 4.1.4.2-26 (same family, Mach by Prandtl-Glauert) for `M > 1.4`; "for unswept wings of high aspect ratio ... a.c. may be taken as that of the 2-D section" (supersonic AC of a biconvex section depends strongly on thickness, DATCOM 4.1.2.2); thickness effect on `x_ac` "much less for moments than for lift" near the sonic LE.
- Bowshock now: centroid of the Mach-box loading (exact linear-theory CP of the planform: consistent with chart 10).

### 3.3 Thickness and leading-edge effects (supersonic)
- DATCOM 4.1.3.2-C: linear theory ignores thickness; "Thickness effects are not important except where the Mach lines lie on or near the wing leading edge" (sonic LE): the LE shock moves forward and `CN_alpha` drops substantially. Correction ratio actual/theory vs `beta/tan Lambda_LE`-related parameter, Fig. 4.1.3.2-60, with `Delta y_L = Delta y/cos Lambda_LE` (upper-surface ordinate difference at 6 % and 0.15 % chord, percent chord, Fig. 2.2.1-8) or `5.85 tan delta_L` for wedge/biconvex edges (`delta_L` semiwedge angle normal to the LE). Chart is an image, not extracted. Derived from MEASURED data in DATCOM 4.1.3.3 refs 11-17, 26, 45 [UNVERIFIED individually].
- Subsonic LE (`m < 1`): LE shape effect small (DATCOM: LE radius and TE angle "minor" for AC); rounded/blunt LE (model rocket fins, square or rounded edges) behaves as a thicker wing: shock detached, windward pressure of the LE face is lost to a stagnation region `[INFERENCE]`. Bowshock's fin lift takes none of this into account; a rocket fin with a blunt LE and `beta/tan Lambda_LE` between 0.8 and 1.2 (e.g. 25-45 deg LE sweep at M = 1.2-1.6) is where an error of order 10-20 % is possible `[INFERENCE: size read from DATCOM's chart description, not from the chart]`.

### 3.4 Recommendation (supersonic)
Keep the Mach-box linear theory for `CN_alpha` and CP (agrees with MEASURED rect AR 1 at M 2.16 to 1-3 %). Add DATCOM's leading-edge thickness correction (Fig. 4.1.3.2-60, a function of `beta/tan Lambda_LE` and the LE wedge/radius parameter) only inside `0.8 < beta/tan Lambda_LE < 1.2`, keyed on the fin's own edge profile (square/rounded/sharp). Expected change: none for sharp thin fins with supersonic or clearly subsonic leading edges; -5..-20 % of `CN_alpha` for blunt-LE fins near the sonic-leading-edge band `[INFERENCE: chart not read]`.

---
## 4. Angle-of-attack nonlinearity (alpha to 20 deg and beyond)

### 4.1 Busemann series: equations and the exact flat plate (MODEL OUTPUT)
- Busemann (1935; *Handbuch der Experimentalphysik* IV, Gasdynamik 1; [UNVERIFIED, not opened]); Liepmann & Roshko, *Elements of Gasdynamics* (1957) [UNVERIFIED]; Ward, *Linearized Theory of Steady High-Speed Flow* (1955) [UNVERIFIED]. As used by Barrowman 1967 App. A (read): surface `Cp_i = K1 eta + K2 eta^2 + K3 eta^3 (+ K* term behind a shock)`, `K1 = 2/beta`, `K2 = ((g+1) M^4 - 4 beta^2)/(4 beta^4)`, `K3 = ((g+1) M^8 + (2 g^2 - 7 g - 5) M^6 + 10 (g+1) M^4 - 12 M^2 + 8)/(6 beta^7)`; `K*` (irreversible third-order rise behind a bow shock, App. A eq. 3) is not used by Bowshock. Assumptions: "all parts of the surface in supersonic flow and small angles; sharp LE; attached shocks; each region independent". Barrowman: "the use of the third-order terms ... slightly enlarges the applicability".
- Flat plate, 2-D: `CN = Cp_w - Cp_l = 2 K1 a + 2 K3 a^3` (even terms cancel) = `(4/beta) a (1 + (K3/K1) a^2)` = Bowshock's factor. My exact oblique-shock/Prandtl-Meyer solution (`shock.py`, gamma 1.4) gives, as ratio to linear `4a/beta` ("exact / Busemann-3 = Bowshock factor"):

| M (K3/K1) | 5 deg | 10 deg | 15 deg | 20 deg |
|---|---|---|---|---|
| 1.5 (1.71) | 1.015 / 1.013 | 1.084 / 1.052 | detached (12.1 deg) / 1.117 | detached / 1.208 |
| 2 (0.81) | 1.006 / 1.006 | 1.027 / 1.025 | 1.064 / 1.055 | 1.138 / 1.099 |
| 3 (1.57) | 1.011 / 1.012 | 1.044 / 1.048 | 1.095 / 1.108 | 1.161 / 1.192 |
| 4 (2.93) | 1.021 / 1.022 | 1.078 / 1.089 | 1.164 / 1.201 | 1.270 / 1.357 |
| 5 (4.72) | 1.033 / 1.036 | 1.121 / 1.144 | 1.249 / 1.323 | 1.403 / 1.575 |

  The series tracks the exact flat plate to within 3 % up to 15 deg for M 1.5-3, and overpredicts by +3..+12 % at 15-20 deg for M >= 4. Max wedge deflection (detachment of the 2-D plate): 12.1 deg (M 1.5), 23.0 (2), 34.1 (3), 38.8 (4), 41.1 (5).

### 4.2 Finite-span effect, MEASURED (NASA TP-1889)
- R. L. Stallings Jr., M. Lamb, *Wing-Alone Aerodynamic Characteristics for High Angles of Attack at Supersonic Speeds*, NASA TP-1889 (July 1981), https://ntrs.nasa.gov/citations/19810021549 (opened, 191 pp.). Ten sharp-wedge-edged wings (Langley UPWT): AR 0.5/1/2/4, `lambda` 0/0.5/1 (TE unswept, x_area-centroid/c_r = 0.611 for all `lambda = 0.5`), area 232.26 cm^2, thickness 1.27 cm, edge included angle stated as 30 deg (their text; a fig. 1c annotation reads 20 deg), M = 1.60, 2.16, 2.86, 3.50, 4.60 (nominal), alpha -5..60 deg, no boundary-layer trip, Re 6.56e6/m at the highest M; forces from **integrated pressures** (windward and leeward tested separately, tabulated Tables I-X for every tap; integrated CN, CA, Cm, Cb, Cn, x_cp, y_cp, z_cp only plotted, Figs. 9-14, poor scan, readings +-0.01-0.02 in CN). The shock detaches at the LE for `alpha + 15 deg` above the 2-D max deflection (23 deg at M 2.16, i.e. above ~8-10 deg for these wings).
- Findings (their text): CN rises with AR; with taper 0 -> 0.5, then flat; CN_cp "approach the area centroid" for alpha > 30 deg regardless of Mach/AR; `Mach 1.6 -> 4.6` CN decreases; shock-expansion for rectangular wings overpredicts CN, "decreases with increasing aspect ratio since the two-dimensional assumption ... is more nearly satisfied". Agreement with Hill, Falunin, Baker, Nielsen (ref. 6) good except reflection-plane data at large alpha (separation).
- My readings of Fig. 9, `lambda = 0.5`, M = 2.16, CN on the wing (pair) area and `CN/alpha` normalised by its value at 10 deg:

| AR | CN at 10/20/30/40 deg | CN/alpha (per rad) at 10, 20, 30 deg | growth 20 deg / 10 deg |
|---|---|---|---|
| 4 | .38/.71/1.05/1.26 | 2.18/2.03/2.00 | 0.93 |
| 2 | .33/.65/.99/1.23 | 1.89/1.86/1.89 | 0.98 |
| 1 | .27/.59/.90/1.17 | 1.55/1.69/1.72 | 1.09 |
| 0.5 | .23/.51/.79/1.06 | 1.32/1.46/1.51 | 1.11 |

  Rectangle AR 1 (Fig. 10): CN/alpha 1.72/1.69/1.72 at 10/20/30 deg (linear 1.54): +10 %. The 2-D exact plate at M 2.16 grows by +10.3 % from 10 to 20 deg (CN/alpha 2.14 -> 2.34, section 4.1 numbers), so **AR >= 2 wings grow 0..-7 % where the 2-D theory predicts +10 %**, while AR <= 1 wings grow +9..+11 % and keep growing to 30 deg (+11..+14 %). `[INFERENCE]`: pressure relief at the tips/vortex-like lift cancels the 2-D third-order gain; wedge edges of 15 deg half-angle (shock detached) differ from the thin flat plate of the theory, so the AR >= 2 reading is a caution, not a calibration.
- Hill, *Experimental Lift of Low-Aspect-Ratio Triangular Wings at Large Angles of Attack and Supersonic Speeds*, NACA RM A57I17 (1957), https://ntrs.nasa.gov/citations/19930089947 (opened). MEASURED: 3 triangular wings AR 3/8, 2/3, 1, 4 % thick modified biconvex, blunt TE, M = 1.96-3.30, alpha to 47 deg, full span on sting. Result: "near zero alpha the normal-force slopes are satisfactorily predicted by linear theory"; nonlinear theories (Kuechemann, Edwards, Brown-Michael) fail above 5 deg; empirical rule valid to 30-35 deg for `0.15 < beta tan eps < 0.8` (`eps` = half apex angle, `tan eps = A/4`): `CN - CN_lin = alpha^(3/2)/(4 (beta tan eps)^(3/4))`, alpha in rad, `CN_lin = (pi A/2)/E(k) alpha` (his eq. 4); `CL_max ~ (A/M)^(1/6)` for `A` 3/8..4, +-5 % (his Fig. 10; effect of A only below A ~ 2; ~-30 % from A 2 to 3/8). Applying eq. 4 at M = 2.16, alpha = 20 deg (MODEL arithmetic): increment 0.151 / 0.090 / 0.053 for A = 0.5 / 1 / 2 on `CN_lin` ~ 0.26 / 0.48 / 0.73, i.e. +57 % / +19 % / +7 % (A = 2 lies outside the stated `beta tan eps` range). Compare TP-1889 trapezoids: +27 % (AR 0.5), +23 % (AR 1) relative to their 5 deg slope (noisy), +11 % / +9 % relative to the 10 deg slope. The nonlinear increment **decreases with Mach number and aspect ratio** (his text: "experiment shows ... decreases markedly with increasing aspect ratio").

### 4.3 DATCOM, Hemsch-Nielsen and stall
- DATCOM 4.1.3.3 (nonlinear, read): `CN = CN_alpha sin(2 a)/2 + CN_aa sin a |sin a|` (eq. 4.1.3.3-a; `CL = CN cos a` pseudo-coefficient form), `CN_alpha` the linear slope (incl. thickness factor), `CN_aa` from charts as function of `beta tan a` (or reciprocal) and an empirical parameter `E` (built from `CN_alpha`, `tan Lambda_LE/beta` and a thickness term; for `Lambda_LE > 62.5 deg` an additional empirical correction); supersonic LE: attached shock => shock-expansion (flat plate adequate, "little accuracy is lost"), detachment starts when `alpha_L + delta_L` exceeds the function of the LE-normal Mach number (Fig. 4.1.3.3-61b; limit `3/(3 sqrt(3)) ...` printed in OCR), transition region, detached => `CN_aa = f(CN_alpha, beta tan a)`; at 90 deg `CN_aa(90) = CN(90)`. Subsonic: `CN_aa` from `CL_max` (4.1.3.4) and the stall angle (values are chart-based, not extracted). AFWAL-TR-81-3130 (Development Feasibility of Missile DATCOM) compares four approaches: fairing from the linear range to 90 deg (DATCOM: "this method seems to be a sound approach ... the disadvantage is the lack of methods in the range 0.6 < M < 1.4"), cross-flow `CN = CN_alpha sin 2a/2 + Cdc sin^2 a` (it "does not adequately handle such phenomena as fin stall and shock detachment"), Polhamus suction analogy, and empirical curve fits (Aiello & Bateman AFFDL-TR-76-55, Eaton) [UNVERIFIED, cited only].
- Hemsch & Nielsen "equivalent angle-of-attack" method (NASA records 19820055578, 19830058792, 19870035663: titles seen, PDFs not available [UNVERIFIED content]) and Nielsen, Hemsch & Smith, ONR-CR-215-226-4F (DTIC AD A054349) / Nielsen AIAA 78-20 *Nonlinearities in Missile Aerodynamics* (cited by TP-1889 as the wing-alone data base) [UNVERIFIED, not opened]: nonlinear fin CN is built on the wing-alone data base of TP-1889 / Baker AEDC-TR-75-124.
- Bowshock now: a flat 20 deg cap and an AR-blind Busemann factor: at 20 deg `+9.9 %` (M 2), `+19 %` (3), `+36 %` (4), `+58 %` (5); that exceeds the exact 2-D flat plate by `+7 %` (M 4) and `+12 %` (M 5) and exceeds the MEASURED growth of AR >= 2 fins; for AR <= 1 fins at M 2 it is close to the measured +9..+11 % between 10 and 20 deg. Below M 1.7 the factor is faded in, so the exact-plate growth at M 1.5 (+8 % at 10 deg) is missing.

### 4.4 Recommendation (alpha nonlinearity)
Keep `CN = CN_alpha * f(alpha)` with the 20 deg cap, but change `f`: (a) for `beta A >= ~2` apply **no** third-order growth (or, if a small growth is wanted, `0.5 min(Busemann, exact 2-D)`, `[INFERENCE: 0.5 is a placeholder fitted to one dataset]`); (b) for `beta A < ~1.5` replace Busemann by Hill's `alpha^(3/2)/(4 (beta A/4)^(3/4))` increment (stated valid `0.15 < beta A/4 < 0.8`), added to the linear value, vanishing for `beta A -> infinity`; (c) cap the series at the exact-plate value for M >= 4. Expected change at 20 deg (assuming (a) = none): AR >= 2 fins `-9 %` (M 2), `-16 %` (M 3), `-26 %` (M 4), `-37 %` (M 5) of fin CN, from the Bowshock factors 1.099/1.192/1.357/1.575; AR <= 1 fins `0..+40 %` relative to now at M 2-3 (Hill +19..+57 % vs Bowshock +10..+19 %; TP-1889 +10..+27 %). Confidence: moderate-low: one wing-alone data set (thick wedge edges) plus Hill's triangles; these are the only measured full-coverage nonlinearity data for flat fins at M 1.5-5 that I found. Rocket flights rarely exceed 5-10 deg at M >= 2, so the effect on flight predictions is small.

---
## 5. Measured datasets (fin/wing-alone), summary

| Source | Config | Mach | Quantities | Access | Form |
|---|---|---|---|---|---|
| Nelson & McDevitt RM A51A12 | rect AR 1/2/4/6, 63A002-010, bump | 0.4-1.1 | CL, CD, Cm vs alpha; slopes vs M | NTRS 19930086595 | plots only |
| Stallings & Lamb TP-1889 | 10 wings AR .5-4, lambda 0-1, 15 deg-half-angle wedge edges | 1.6-4.6 | pressures (all taps), integrated CN, CA, Cm, x_cp, y_cp, alpha -5..60 | NTRS 19810021549 | pressures tabulated (Tables I-X), integrals plotted |
| Hill RM A57I17 | triangle AR 3/8, 2/3, 1, 4 % | 1.96-3.30 | CL, CN vs alpha to 47 deg, CL_max | NTRS 19930089947 | plots |
| Emerson TN 3671 | clipped triangular, bump | transonic | lift, moment | NTRS 19930084950 | not opened |
| Turner RM L50H11 | AR 4, 4 sweeps, max lift | transonic | CL_max | NTRS 19930086302 | not opened |
| Barrowman thesis comparisons: Aerobee 350 wind tunnel (ref. 14), Tomahawk roll forcing (unpublished), Basic Finner roll damping (ref. 21) | whole vehicles | 2-8 | CN_alpha, x_cp (dev. 7.8 %, 1.2 %) | NTRS 20010047838 | plots |
| Few & Fournier RM L54B25 | AR 4 and 3, lambda 0 and 0.143, 2-4.5 % thick, quarter-chord sweep -14..45 deg, bump | 0.6-1.18 (alpha -10..32 deg) | lift, drag, moment, y_cp | NTRS 19930093723 (summary opened); finding: thinning 3 % -> 2 % gives "a large increase in lift-curve slope" | plots |
| Falunin et al. 1968 (Fluid Dyn. 3(5)), Baker AEDC-TR-75-124 (1976, M 0.6-3, alpha 0-180 deg), Aiello & Bateman AFFDL-TR-76-55, Nielsen-Hemsch-Smith ONR-CR-215-226-4F (AD A054349), Basic Finner (Murphy, BRL), McDevitt NACA Rep. 1253 (NTRS 19930092253, rectangular wings, transonic similarity), Wiley RM L52I30 (NTRS 19930087336, high alpha transonic) | various | | | [UNVERIFIED], cited in TP-1889, ADA127378, DATCOM | |
| DATCOM refs 47-51 (Nelson-McDevitt, Emerson, Turner, Stanbrook RAE TN Aero 2328, Karris AFTR 6669) | trapezoid wings | 0.6-1.4 | CL_alpha | cited in DATCOM 4.1.3.2 | |

## 6. Recommendations in one place

| Regime | Recommendation | Bowshock today | Expected change |
|---|---|---|---|
| Subsonic M <= 0.9 | Keep Diederich/Barrowman `CN_alpha`; replace quarter-MAC + aft drift by a Prandtl-Glauert lifting-surface AC (small VLM or DeYoung-Harper chart) | quarter-MAC, aft drift to 0.33 MAC | CN_alpha: 0-3 %; CP: -0.13..+0.12 MAC (M <= 0.5), forward 0.02-0.20 MAC at M = 0.9 |
| Transonic 0.8-1.2 | Keep quartic CN_alpha bridge; CP anchors: lifting-surface AC (0.9), slender-wing CP (1.0), Mach-box centroid (1.05-1.1) | one smoothstep 0.9-1.05 from drifted subsonic CP | CN_alpha <10 % (AR <= 2); CP forward 0.05-0.15 MAC in 0.8-1.0 |
| Supersonic | Keep Mach-box; add DATCOM LE-thickness correction in the near-sonic-LE band | none | 0 (sharp fins); -5..-20 % blunt-LE fins near `beta/tan Lambda_LE ~ 1` `[INFERENCE]` |
| alpha nonlinearity | AR-aware: none for `beta A >= 2`, Hill increment for `beta A < 1.5`, cap at the exact plate for M >= 4 | AR-blind Busemann cubic, 20 deg cap | -9..-37 % at 20 deg for AR >= 2, M 2-5; 0..+40 % for AR <= 1 |

## 7. Could not find / not done
- Barrowman's formula consistency with the thesis-in-NTRS copy not diffed (OCR of eq. 3-6 garbled; the Bowshock code form was used and checked against PG-VLM instead).
- DATCOM figure values (Figs. 4.1.3.2-49/53/54/56/60, 4.1.4.2-26/30/33, 4.1.3.3-59/60/63) are images in the OCR text; I read none of them numerically. Table 4.1.3.2-B (transonic accuracy) not recovered.
- No measured swept-fin slope at M 0.8-0.95 or measured fin CP above M 1.1 opened; no tabulated CN(M) for a Basic Finner-type fin pair (Murphy/BRL not found on NTRS, not searched in DTIC).
- Busemann 1935, Liepmann-Roshko, Ward, Kuechemann, Lomax-Byrd, AIAA 2007-3937 full text, Aiello-Bateman, Hemsch-Nielsen PDFs: not opened.
- Mach-box solver not executed (no cargo); statements about its values at M 1.05 are inferences.
- TP-1889 CN(alpha) values are my readings of poor scans (+-0.01-0.02); the tabulated pressures could be integrated for exact CN if needed.

---------------------------------------------------------------------------------------------------------------------------------

# Part 3: Body-fin interference, carry-over, afterbody / gap / boattail, fin-fin and wing-tail interference, non-linear alpha (LitLift)

Conventions: MEASURED = wind tunnel / free flight / flight data. MODEL = theory, other programs, or my own hand computations. Nothing is copied from RASAero, OpenRocket or other programs.
"(mine)" marks arithmetic or digitising I did. Working files (not deliverable): `/tmp/aero-research/pdf/` (downloads), `/tmp/aero-research/dig/` (digitiser scripts and tables), `/tmp/aero-research/bfcheck/` (a scratch crate outside the repo that calls `bowshock-sim` as a library; the repo was not edited).

## A. What Bowshock does today (code read: `aero/fin_lift.rs`, `aero/fin.rs`, `aero/mod.rs`, `aero/model.rs`)

| Item | Bowshock |
|---|---|
| Subsonic body-fin interference (Mach <= 0.9) | one factor on the fin: `K_fb = 1 + tau`, `tau = r/(r+s)` (`s` exposed span), i.e. the slender-body `K_W(B)` only; the body's own carry-over lift `K_B(W)` is not counted at all. Source: Niskanen 2009 eqs. 3.55-3.56, who writes "Of these the former [fin in presence of body] is significantly larger; the latter [body in presence of fins] is therefore ignored" (thesis p. 34). |
| Supersonic body-fin interference (Mach >= 1.05) | `K_W(B) + w K_B(W)` on the fin's lift, `K_W(B)+K_B(W) = (1+tau)^2` (slender body), `w = 1/(1 + (x/3.2)^2)`, `x = beta (r+s)/c_r`, **own fit** to Arcas and Basic Finner. Both parts are applied at the fin's chordwise CP; the carry-over has no CP of its own. Smootherstep between Mach 0.9 and 1.05. |
| Afterbody | none: the formula does not know whether there is body behind the fin trailing edge. |
| Root on a boattail | the fin stands on the full radius of its body segment; no local-radius or boattail treatment. |
| Gap / cut-out | none. |
| Fin-fin (more than 4 fins) | `fin_fin_factor`: 1 up to 4 fins, then 0.948, 0.913, 0.854, 0.81 for 5..8 and 0.75 beyond (Niskanen eq. 3.54), times `N/2` fins' lift (`roll_factor`, independent of roll angle). |
| Roll angle of the fin set | none: `sum sin^2 = N/2` for N >= 3, so a "+" and an "x" four-fin rocket are identical. |
| Wing-tail (fin set behind fin set, canards) | none: every fin set sees the undisturbed stream; sets whose root chords overlap are only counted together for the fin-fin factor. |
| Alpha dependence of the interference | none: the same `K` at all alpha; fin lift grows only by the Busemann term (Mach >= 1.2, blended to 1.7) and is capped at 20 deg. |

## B. The primary source: NACA Rep. 1307 (Pitts, Nielsen & Kaattari)

**Citation.** W. C. Pitts, J. N. Nielsen, G. E. Kaattari, *Lift and Center of Pressure of Wing-Body-Tail Combinations at Subsonic, Transonic, and Supersonic Speeds*, NACA Report 1307, 1957 (the printed copy at NTRS carries 1959; NTRS gives 1957-01). Supersedes Nielsen, Kaattari & Anastasio, NACA RM A53G08 (12 Nov 1953), https://ntrs.nasa.gov/citations/19930093732.
**URL (opened, 78 pages; I rendered the chart pages at 300 dpi and read them).** https://ntrs.nasa.gov/citations/19930091008 ; PDF https://ntrs.nasa.gov/api/citations/19930091008/downloads/19930091008.pdf (also https://www.pdas.com/refs/rep1307.pdf).
**Scope and stated accuracy.** Pointed bodies with wings and tails on uniform-diameter sections, small alpha and incidence, Mach 0 to about 4; "the present method predicts lift-curve slope to within +-10 percent for most combinations through the speed range considered", "the center-of-pressure positions are predicted to within +-0.02 body length", "in the transonic range, nonlinear effects can reduce the accuracy"; wing-tail interference "can change the combination lift by as much as 35 to 40 percent" (Conclusions, PDF p. 35). Correlation figures 16 (supersonic) and 18 (subsonic) show +-10 %; Fig. 19 shows the Mach trend is followed but "in the transonic range the estimated magnitudes tend to be too small because of nonlinear transonic effects".

### B.1 Definitions and the slender-body factors (equations 2-8, 19-21; Chart 1)

Wing alone = the two exposed panels joined at their roots. For the combination at angle of attack alpha (wing incidence 0):
`C_L = [K_N + K_W(B) + K_B(W)] (C_L,alpha)_W alpha`, with `K_W(B) = L_W(B)/L_W,alone`, `K_B(W) = L_B(W)/L_W,alone` (lift carried onto the body by the wing, relative to the wing-alone lift), `K_N` the nose. For incidence `delta`, `k_W(B)`, `k_B(W)` are the analogues.
Slender-body values with `r/s` body radius over **total** semispan (my `tau`): `K_W(B)+K_B(W) = (1 + r/s)^2` (the slender-body lift of a body of radius r carrying a wing of semispan s; eq. 21 gives `K_B(W)` in closed form and Chart 1 plots it), `k_B(W)` is close to a straight line `r/s` in Chart 1 (read by eye). Table (mine: computed from Spreiter's closed form that Bowshock already uses, and checked against Chart 1 at r/s = 0.5: chart 1.45 / 0.82, formula 1.450 / 0.800):

| r/s | K_W(B) | K_B(W) | (1+r/s)^2 |
|---:|---:|---:|---:|
| 0 | 1.000 | 0.000 | 1.000 |
| 0.1 | 1.077 | 0.133 | 1.210 |
| 0.2 | 1.162 | 0.278 | 1.440 |
| 0.3 | 1.253 | 0.437 | 1.690 |
| 0.4 | 1.349 | 0.611 | 1.960 |
| 0.5 | 1.450 | 0.800 | 2.250 |
| 0.6 | 1.555 | 1.005 | 2.560 |
| 0.8 | 1.773 | 1.467 | 3.240 |
| 1.0 | 2.000 | 2.000 | 4.000 |

Validity (Rep. 1307 pp. 4-9): `K_W(B)` from slender-body theory is within 5 % of the linear-theory values of rectangular wings for beta A from 2 to 6 (Chart 2: the linear values lie slightly below, by about 2-4 % at r/s 0.2-0.6); the report says to use slender-body `K_W(B)` for all combinations. The slender `K_B(W)` is **not** safe once the fin Mach cone reaches the body (below).

### B.2 Supersonic `K_B(W)`: the planar model and the "afterbody" / "no afterbody" charts (Charts 4(a), 4(b); eqs. 22-31)

Physics (pp. 6-7): "a point on the wing is a source of lifting disturbances which move along the downstream Mach cone"; the body only displaces them downstream ("delayed reaction" of Lagerstrom & Van Dyke, Douglas SM-13432, 1949). "Behind the Mach helix originating at the trailing-edge, root-chord juncture ... the reaction tends to cancel the lift carried over". The body is collapsed to a plane (Fig. 4(b)); the lift on the body is the half-wing's pressure integrated over the shaded strip and doubled.
- With afterbody (long enough that the body extends past the Mach line from the trailing-edge root): the upper limit of the integral of eqs. 23/25 is `c_r + beta eta` (`eta` the spanwise coordinate on the planar body strip, so up to `c_r + beta r` at the body-wing junction; chart 4(a)).
- No afterbody (the body ends at the wing trailing edge, which is every rocket whose fins sit flush with the base): the upper limit is `c_r` (eqs. 30/31, chart 4(b)). "For small values of 2 beta r/c_r there is very little effect of the afterbody on K_B(W) but, for large values, the effect can be as large as several hundred percent." "At subsonic speeds no distinction is made between afterbody and no-afterbody cases."
- **Intermediate (finite) afterbody lengths are not charted in Rep. 1307.** Only the two limits are. I searched: finite-afterbody treatments exist as (i) Lagerstrom & Graham, *Aerodynamic Interference in Supersonic Missiles*, Douglas Aircraft SM-13743, July 1950 (flat afterbodies; linear theory finds the lift rises with afterbody length to an optimum then falls; "the first few body diameters of afterbody length are the most effective", as summarised by Nielsen & Kaattari NACA RM A51J04, PDF p. 20: https://ntrs.nasa.gov/citations/19930086955 [text read]); (ii) N. R. Vira & D.-N. Fan, *Supersonic wing-body center of pressure with finite afterbodies*, AIAA Journal 20(8), Aug 1982 (NTRS 19820054401, abstract only: "closed-form formulas for the effects of finite afterbodies on the longitudinal center of pressure location ... solutions for the case of negative afterbodies ... double integral for subsonic and supersonic leading edges and no afterbody and full afterbody"; the paper itself is paywalled and I did not read it, so its formulas are not quoted here); (iii) the statement in Nielsen, NASA TM-100063 (1988), p. 6: "the length of the afterbody probably can have a significant effect on K_B ... this is a good problem for further work, possibly using an Euler code", and "where is the center-of-pressure location for the lift carryover onto the body from the fin? ... needs future attention". No tabulated K_B(W) versus afterbody length was found. The planar-model integral (eq. 23 with an upper limit between `c_r` and `c_r + beta r`) is the way to get one [my reading of the derivation; INFERENCE that the truncated integral gives the intermediate values].

**Selection rule (p. 8):** use the slender-body `K_B(W)` of Chart 1 if `beta A (1 + lambda) (1/(m beta) + 1) <= 4`; use the planar-model value of Chart 4 only if it is `> 4` (the tip Mach cone then falls on the body). `A` = aspect ratio of the exposed wing alone, `lambda` taper ratio c_t/c_r, `m = cot(Lambda_LE)` (leading-edge sweep), `beta = sqrt(M^2-1)`. Barrowman 1967 uses the same rule (his eq. 3-99) and his "Figure 3-9 Supersonic K_B(T)" is Chart 4(b) (I compared the pages), his "Figure 3-11" is Chart 14(b): **Barrowman's own supersonic method is the no-afterbody planar model**; Niskanen/OpenRocket and Bowshock use only the subsonic `K_T(B) = 1 + tau`.

**How to read Chart 4.** The ordinate is `Y = K_B(W) [beta (C_L,alpha)_W] (1 + lambda) (s/r - 1)` (`s` total semispan from the axis, `r` body radius, `(C_L,alpha)_W` per radian on the wing-alone planform), the abscissa `X = 2 beta r / c_r`, curve parameter `beta m`. So
`K_B(W) = Y(X, beta m) / [ beta C_L,alpha (1 + lambda)(s/r - 1) ]`. (I checked the normalisation: for a small body, X = 0.2, beta m = infinity, rectangular wing beta A = 2, the no-afterbody value is K_B(W) = 0.10, the slender-body value at r/s = 0.09 is 0.12.)

#### Digitised Chart 4(b), no afterbody (NACA Rep. 1307 PDF p. 54 = printed p. 50; figure "CHART 4.-Concluded, (b) No afterbody")
Method (mine): page image at 300 dpi (the PDF holds a 2685 x 3547 JPEG), axes calibrated on the printed grid (0.2 in X, 0.5 in Y), grid lines masked, the 8 curves traced column by column over about 850 columns, outliers (the text box, labels) rejected, local linear fits, light monotone smoothing (changes at most 2.7 %). Overlay checked by eye. **Uncertainty +-2 %; +-5 % for X <= 0.3 where the upper curves leave the frame.** Columns: `beta m` (infinity = unswept leading edge).

| X = 2 beta r / c_r | inf | 4 | 2 | 1 | 0.8 | 0.6 | 0.4 | 0.2 |
|---|---|---|---|---|---|---|---|---|
| 0.2 | 6.142 | 5.230 | 4.549 | 3.612 | 3.099 | 2.576 | 1.853 | 0.948 |
| 0.3 | 5.464 | 4.644 | 4.028 | 3.189 | 2.679 | 2.238 | 1.612 | 0.819 |
| 0.4 | 4.850 | 4.115 | 3.571 | 2.817 | 2.320 | 1.948 | 1.412 | 0.711 |
| 0.5 | 4.304 | 3.646 | 3.175 | 2.493 | 2.019 | 1.703 | 1.246 | 0.621 |
| 0.6 | 3.736 | 3.154 | 2.761 | 2.155 | 1.726 | 1.465 | 1.076 | 0.531 |
| 0.8 | 3.100 | 2.607 | 2.290 | 1.787 | 1.424 | 1.220 | 0.890 | 0.435 |
| 1.0 | 2.537 | 2.135 | 1.867 | 1.474 | 1.173 | 1.013 | 0.730 | 0.359 |
| 1.2 | 2.119 | 1.790 | 1.551 | 1.240 | 0.985 | 0.858 | 0.612 | 0.310 |
| 1.4 | 1.815 | 1.538 | 1.325 | 1.062 | 0.841 | 0.740 | 0.525 | 0.274 |
| 1.6 | 1.590 | 1.349 | 1.162 | 0.929 | 0.734 | 0.646 | 0.456 | 0.245 |
| 1.8 | 1.419 | 1.202 | 1.036 | 0.827 | 0.653 | 0.568 | 0.402 | 0.218 |
| 2.0 | 1.284 | 1.083 | 0.933 | 0.748 | 0.589 | 0.503 | 0.360 | 0.194 |
| 2.2 | 1.172 | 0.985 | 0.846 | 0.685 | 0.533 | 0.451 | 0.329 | 0.172 |
| 2.4 | 1.072 | 0.906 | 0.773 | 0.632 | 0.488 | 0.410 | 0.303 | 0.153 |
| 2.6 | 0.984 | 0.838 | 0.712 | 0.586 | 0.455 | 0.379 | 0.280 | 0.138 |
| 2.8 | 0.907 | 0.775 | 0.662 | 0.547 | 0.426 | 0.351 | 0.257 | 0.124 |
| 3.0 | 0.840 | 0.720 | 0.618 | 0.510 | 0.398 | 0.327 | 0.236 | 0.111 |
| 3.2 | 0.785 | 0.673 | 0.576 | 0.472 | 0.372 | 0.307 | 0.218 | 0.101 |
| 3.4 | 0.739 | 0.632 | 0.543 | 0.437 | 0.347 | 0.291 | 0.201 | 0.093 |
| 3.6 | 0.698 | 0.594 | 0.514 | 0.407 | 0.326 | 0.278 | 0.187 | 0.087 |
| 3.8 | 0.664 | 0.565 | 0.486 | 0.382 | 0.309 | 0.270 | 0.175 | 0.085 |
| 3.9 | 0.643 | 0.546 | 0.470 | 0.367 | 0.298 | 0.268 | 0.168 | 0.084 |

#### Digitised Chart 4(a), with afterbody (PDF p. 53 = printed p. 49, "(a) Afterbody")
The page is a warped scan (the grid lines are tilted by up to 19 px over the plot, 1560 versus 1552 on one edge and 2840 versus 2859 on the other), so I calibrated every grid line locally (cubic fit per line) instead of by four corners, tracked the 18 curves from the left edge where they are separate, and filled gridline gaps by continuity. Same uncertainty (+-2 %, +-5 % for X <= 0.3).

| X | inf | 10 | 7 | 4 | 3 | 2 | 1.6 | 1.2 | 1.0 | 0.9 | 0.8 | 0.7 | 0.6 | 0.5 | 0.4 | 0.3 | 0.2 | 0.1 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.2 | 6.42 | 5.88 | 5.74 | 5.46 | 5.42 | 5.04 | 4.72 | 4.35 | 3.89 | 3.63 | 3.38 | 3.28 | 2.93 | 2.52 | 2.09 | 1.64 | 1.09 | 0.54 |
| 0.4 | 6.20 | 5.74 | 5.59 | 5.21 | 4.96 | 4.55 | 4.27 | 3.90 | 3.59 | 3.41 | 3.15 | 2.89 | 2.57 | 2.22 | 1.83 | 1.39 | 0.92 | 0.42 |
| 0.6 | 5.74 | 5.33 | 5.17 | 4.82 | 4.57 | 4.17 | 3.92 | 3.55 | 3.26 | 3.08 | 2.84 | 2.61 | 2.30 | 1.99 | 1.63 | 1.23 | 0.80 | 0.34 |
| 0.8 | 5.46 | 5.06 | 4.91 | 4.57 | 4.33 | 3.95 | 3.71 | 3.34 | 3.06 | 2.89 | 2.67 | 2.44 | 2.16 | 1.86 | 1.51 | 1.14 | 0.74 | 0.31 |
| 1.0 | 5.19 | 4.80 | 4.65 | 4.34 | 4.11 | 3.74 | 3.51 | 3.15 | 2.87 | 2.72 | 2.52 | 2.29 | 2.03 | 1.74 | 1.41 | 1.06 | 0.68 | 0.28 |
| 1.2 | 4.97 | 4.58 | 4.45 | 4.14 | 3.92 | 3.56 | 3.34 | 2.99 | 2.73 | 2.59 | 2.39 | 2.17 | 1.92 | 1.65 | 1.32 | 1.00 | 0.63 | 0.27 |
| 1.4 | 4.77 | 4.40 | 4.27 | 3.97 | 3.75 | 3.41 | 3.19 | 2.86 | 2.61 | 2.47 | 2.28 | 2.07 | 1.83 | 1.56 | 1.26 | 0.95 | 0.60 | 0.25 |
| 1.6 | 4.60 | 4.25 | 4.11 | 3.82 | 3.61 | 3.27 | 3.06 | 2.73 | 2.50 | 2.37 | 2.18 | 1.98 | 1.75 | 1.49 | 1.20 | 0.90 | 0.57 | 0.24 |
| 1.8 | 4.45 | 4.11 | 3.97 | 3.69 | 3.48 | 3.15 | 2.94 | 2.63 | 2.41 | 2.29 | 2.09 | 1.91 | 1.67 | 1.42 | 1.15 | 0.85 | 0.54 | 0.23 |
| 2.0 | 4.31 | 3.99 | 3.85 | 3.58 | 3.37 | 3.04 | 2.84 | 2.54 | 2.33 | 2.20 | 2.01 | 1.84 | 1.61 | 1.36 | 1.10 | 0.81 | 0.51 | 0.22 |
| 2.4 | 4.08 | 3.77 | 3.64 | 3.37 | 3.17 | 2.86 | 2.67 | 2.38 | 2.19 | 2.06 | 1.88 | 1.73 | 1.50 | 1.27 | 1.02 | 0.75 | 0.47 | 0.21 |
| 2.8 | 3.89 | 3.59 | 3.46 | 3.20 | 3.02 | 2.72 | 2.53 | 2.25 | 2.08 | 1.95 | 1.77 | 1.63 | 1.41 | 1.20 | 0.95 | 0.70 | 0.44 | 0.20 |
| 3.2 | 3.72 | 3.44 | 3.31 | 3.06 | 2.89 | 2.60 | 2.41 | 2.15 | 1.98 | 1.86 | 1.69 | 1.55 | 1.34 | 1.14 | 0.92 | 0.67 | 0.42 | 0.19 |
| 3.6 | 3.58 | 3.31 | 3.19 | 2.95 | 2.79 | 2.50 | 2.33 | 2.08 | 1.90 | 1.79 | 1.63 | 1.48 | 1.29 | 1.10 | 0.89 | 0.65 | 0.40 | 0.18 |
| 3.9 | 3.48 | 3.23 | 3.12 | 2.89 | 2.73 | 2.44 | 2.28 | 2.04 | 1.86 | 1.74 | 1.58 | 1.43 | 1.26 | 1.09 | 0.89 | 0.64 | 0.40 | 0.16 |

(The finer 0.1-step tables of both charts are in `/tmp/aero-research/dig/c4a_final.json` and `c4b_final.json`.) At X = 0.2 the two charts agree within 4 % for beta m = infinity (6.42 vs 6.14), as the text says ("very little effect of the afterbody for small 2 beta r/c_r"). At X = 3.9 the afterbody triples or quintuples the carry-over.

### B.3 Where the carry-over load acts (Charts 14, 15, 16; eqs. 64-71)

Rep. 1307 puts the body's carry-over lift at its own centre `(x/c_r)_B(W)` measured from the wing-body leading-edge juncture, **not** at the wing's CP.
- **Chart 14(b), supersonic, no afterbody** (PDF p. 68; digitised, +-0.01): `(x/c_r)_B(W)` rises from 0.500 at `beta d/c_r = 0` (`d` = body diameter; this is my `X`) to 0.553 / 0.587 / 0.614 / 0.640 at X = 0.1 / 0.2 / 0.3 / 0.4 (beta m = 0.2 curve) and 0.651 / 0.657 / 0.662 / 0.665 at 0.5 / 0.6 / 0.7 / 0.8, then stays at 0.667 (2/3 of the root chord) for X >= 1; the beta m = infinity curve is lower by 0.01-0.015 for X < 0.8 and joins 0.667 above. Valid under the same selection rule. For small X (slender wing, `beta A -> 0`) use Chart 15 (afterbody case only).
- **Chart 14(a), supersonic, with afterbody** (digitised, +-0.02; beta m = infinity / 1 / 0.1 curves lie within 0.03): 0.51 at X = 0, 0.56 at 0.1, 0.62 at 0.2, 0.67 at 0.3, 0.73 at 0.4, 0.79 at 0.5, 0.83 at 0.6, 0.88 at 0.7, 0.93 at 0.8, 1.02 at 1.0, 1.11 at 1.2, 1.18 at 1.4, 1.27 at 1.6, 1.35 at 1.8, 1.43 at 2.0, 1.51 at 2.2 (about 1.7-1.9 at 2.8, not tabulated): the lift sits behind the fin trailing edge once X > 0.9.
- **Chart 16, subsonic** (lifting-line image vortices, PDF p. 72; for `beta A >= 4` fully lifting-line, extrapolated to the slender-body value at beta A = 0): `(x/c_r)_B(W)` for taper 1 (rectangular, curve independent of r/s): 0.100 at beta A = 0.5, 0.158 at 1.0, 0.192 at 1.5, 0.212 at 2, 0.232 at 3, 0.244 at 4, 0.249 at 5 and above (digitised, +-0.005); for taper 0 and 1/2 the plateau (beta A >= 4) is 0.25 at r/s = 0, then 0.195 / 0.173 / 0.163 (taper 0) and 0.222 / 0.211 / 0.204 (taper 1/2) at r/s = 0.2 / 0.4 / 0.6. In words: **subsonically the body's carry-over acts near the quarter point of the root chord**, i.e. close to where Bowshock already puts it (the fin's quarter chord of the MAC), but forward of it for swept fins by `x_MAC,LE - 0` ahead.
- Charts 10 and 11 (wing-alone CP, supersonic by linear theory and subsonic by lifting line, `(x/c_r)_W` against beta A for taper 0, 1/2, 1 and three sweep families) are the charts Bowshock's Mach-box solver replaces; `K_W(B)` acts at the wing-alone CP ("`(x/c_r)_W` for the wing alone is the best representation of the CP of the wing in presence of the body for all aspect ratios", p. 17); I did not digitise them.

### B.4 Wing-tail (vortex) interference, canards (eqs. 39-49, 55; Charts 5-7)

For a second lifting surface behind the first (a canard rocket, two fin sets, a tail behind wings) each wing panel sheds one rolled-up vortex; the tail sees its downwash by strip theory: `C_L,T(V) = (C_L,alpha)_W (C_L,alpha)_T [K_W(B) alpha + k_W(B) delta_W] i (s_T - r_T) / (2 pi A_T (s_W - r_W))` (eq. 45), with `i` from Chart 7 (a function of the vortex lateral and vertical position at the tail, Charts 5 (subsonic) and 6 (supersonic) for the vortex span, and of the tail geometry); the same lateral position model gives a body lift between wing and tail (eq. 49, `C_L,B(V)`). "The wing-tail interference can change the combination lift by as much as 35 to 40 percent" and "by as much as 10 to 20 percent of the body length" in CP (Conclusions); for a delta wing with supersonic edges at alpha beyond 3 deg the one-vortex model fails (Fig. 37). The method is for wing and tail with `beta A` large enough for vortices to be well defined; for a rocket with fins on **one** station none of this applies, for a canard rocket it is the missing term (Bowshock: none). Also: Morikawa, *Supersonic Wing-Body-Tail Interference*, J. Aero. Sci. 19(5), 333-340 (1952); Lomax & Byrd, NACA TN 2554 (1951); Alden & Schindel, MIT Meteor Rep. 53 (1950); Lagerstrom & Graham (above).

### B.5 Wing-body gap, cut-out, afterbody geometry, boattail

- **Gap between fin root and body** (all-movable fins, fins on stand-offs): D. W. Dugan & K. Hikido, *Theoretical Investigation of the Effects upon Lift of a Gap between Wing and Body of a Slender Wing-Body Combination*, NACA TN 3224, Aug 1954, https://ntrs.nasa.gov/citations/19930084145 (opened): slender-body theory "predicts large losses in lift even for minute gap widths; it is anticipated that viscosity and compressibility will reduce such losses in practice"; the loss is bigger when body and wing are both at angle of attack (the rocket case) than for wing incidence alone, and bigger for larger r/s. Measured: D. W. Dugan, NACA RM A55D08 (27 May 1955), https://ntrs.nasa.gov/citations/19930088635 (opened), moderately slender wing-body, **Mach 1.4**: "the large losses in lift due to gap effects predicted by theory are realized only for angles of attack or wing deflection near zero and for gap widths larger than 5 percent of the wing semispan; percent losses tend to diminish as the angle increases, and for gaps less than 1 percent of the semispan are very small except at angles near zero"; a gap moves the wing CP rearward for small gaps and forward for wide ones. Rep. 1307 (p. 29) excludes "large gaps between wing and body". Practical rule for Bowshock (INFERENCE): ignore gaps below 1 % of the span, below 5 % do not apply the theoretical loss.
- **Cut-out** (a notch in the root, fins on a pod): no published treatment found; behaves as a gap and a smaller effective `r` [INFERENCE].
- **Root on a boattail (or flare):** Rep. 1307 (p. 31): "for the few cases for which varying body diameters were encountered ... an average constant radius was assumed, and it was found that the estimated values correlated within +-10 percent"; "theoretically, boattailing of the afterbody should have the effect of decreasing the lift of the combination if the flow follows the body. Because of flow separation, it is expected that little, if any, lift will be lost." Nielsen & Kaattari RM A51J04 says the same. So the published recommendation is: use the mean body radius over the root chord in `tau`; do not apply the full slender-body boattail loss behind separated flow [for Bowshock this is a statement about the body's boattail component, whose CNalpha = 2 (A_end - A_start)/A_ref is negative].
- **Afterbody shape:** same RM A51J04 passage: lift on the afterbody depends on its length; 1-3 diameters most effective; "whether such considerations are also valid for cylindrical afterbodies is not clear".

## C. My hand checks of the supersonic `K_B(W)` against measured data (MODEL vs MEASURED; method: Bowshock's own component numbers, fin factor swapped)

Procedure (mine, in `/tmp/aero-research/bfcheck`): run Bowshock's `Aero` (library, unchanged) on the geometry; take its fin CNalpha at alpha = 0 and divide by its current factor `K_cur = K_W(B) + w K_B(W)` to get the wing-alone `C_L,alpha`; recompute `K_B(W)` from Chart 4(b) (no afterbody) or 4(a), with `K_W(B)` the same slender-body value, using the selection rule (slender-body `K_B(W)` where beta A (1+lambda)(1/(m beta)+1) <= 4); put the new factor back; add the unchanged body part. The body part (Bowshock) is itself 10-30 % uncertain in the fins-off comparison of `validation_arcas_anf.rs`, so differences below about 5 % are not significant.

**Arcas (NASA TN D-4014, Babb & Fuller 1967, MEASURED, Mach 1.5-4.63, secant alpha 0-4 deg; plotted not tabulated).** Fin geometry from `bowshock-reference::arcas` (r = 28.6 mm, root 85.9, tip 55.0, exposed span 53.4, LE sweep offset 30.9 mm; tau = 0.349, lambda = 0.64, m = 1.73, A = 1.52). `K_B(W)` slender = 0.520. CNalpha (per rad):

| Mach | data | Bowshock now (`w` fit) | chart 4(b) | chart 4(a) | slender (w = 1) | K_B(W): 4(b) / 4(a) / fit |
|---:|---:|---:|---:|---:|---:|---|
| 1.50 | 13.85 | 16.11 (+16 %) | 14.60 (+5 %) | 15.95 | 16.50 | 0.270 / 0.447 / 0.467 |
| 1.80 | 12.63 | 13.69 (+8 %) | 12.18 (-4 %) | 13.47 | 14.24 | 0.198 / 0.400 / 0.433 |
| 2.30 | 10.14 | 11.64 (+15 %) | 10.45 (+3 %) | 11.55 | 12.36 | 0.140 / 0.359 / 0.376 |
| 2.96 | 8.97 | 10.13 (+13 %) | 9.34 (+4 %) | 10.23 | 10.95 | 0.106 / 0.334 / 0.307 |
| 3.96 | 7.69 | 8.57 (+11 %) | 8.13 (+6 %) | 8.81 | 9.43 | 0.077 / 0.307 / 0.225 |
| 4.63 | 7.46 | 7.94 (+6 %) | 7.64 (+2 %) | 8.21 | 8.78 | 0.065 / 0.293 / 0.184 |

Mean |error|: Bowshock now 11.7 % (all positive), chart 4(b) 4.1 % (signed mean +2.9 %), chart 4(a) 12.4 %. (Last column: the `K_B(W) = w * 0.52` that the own fit leaves, slender-body 0.520.) So the fit keeps 0.47 to 0.18 of the carry-over where the published no-afterbody chart has 0.27 to 0.065. **The published no-afterbody chart reproduces the Arcas fins-on slopes better than the own fit.**

**Basic Finner (DREV-TM-9703 / DRDC / Yayla replots, MEASURED, Mach 1.06-2.75, free flight and tunnel; Bowshock's digitised points from `bowshock-reference::anf`).** Rectangular fins, root chord 1 cal, exposed span 1 cal, body 1 cal diameter, flush with the base (no afterbody), tau = 1/3, A = 2, lambda = 1, m beta = infinity. Chart 4 is valid for Mach >= 1.45 (criterion = 4 at beta A = 2, i.e. beta = 1.0). CNalpha (alpha -> 0):

| Mach | data (WT or FF) | Bowshock now | chart 4(b) | chart 4(a) | slender |
|---:|---:|---:|---:|---:|---:|
| 1.48 | 14.15 (WT) | 14.05 (-1 %) | 12.60 (-11 %) | 14.20 (0 %) | 14.78 |
| 1.73 | 11.92 (WT) | 11.73 (-2 %) | 10.50 (-12 %) | 11.84 (-1 %) | 12.63 |
| 1.80 | 11.29 (FF) | 11.25 (0 %) | 10.09 (-11 %) | 11.36 (+1 %) | 12.17 |
| 1.99 | 10.60 (WT) | 10.29 (-3 %) | 9.33 (-12 %) | 10.45 (-1 %) | 11.28 |
| 2.37 | ~10.1 (FF, 2.35-2.41) | 9.36 (-7 %) | 8.69 (-14 %) | 9.58 (-5 %) | 10.40 |
| 2.48 | 9.34 (WT) | 9.21 (-1 %) | 8.60 (-8 %) | 9.45 (+1 %) | 10.26 |
| 2.70 | 8.88 (FF, 2.67-2.75) | 8.91 (0 %) | 8.41 (-5 %) | 9.17 (+3 %) | 9.96 |

**The Basic Finner prefers chart 4(a) (the afterbody chart) even though its fins are flush with the base; chart 4(b) under-predicts by 8-12 %.** The two measured sets therefore bracket the published no-afterbody case: Arcas (4 swept, tapered fins, with a short boattail behind) +2..+6 % with 4(b); Basic Finner (4 unswept fins, no boattail) -5..-14 %. Both are inside the report's own +-10 % band for most points. A candidate cause for the Basic Finner offset is the body part (Bowshock's fins-off body tube term, 0.03 to 1.6 per rad, comes from the Syvertson-Dennis carry-over and is itself uncertain; removing 1.0 per rad of body lift at Mach 3 moves the fin factor by 15 %), not the interference [INFERENCE; not tested].

**NASA TM-2005-213541 (Allen 2005, MEASURED, Mach 0.6-3.95, tabulated machine-readable; the LiftData agent computed CNalpha and CP from the ASCII tables).** Geometry read by me from its Figs. 6 and 9: body D = 3.15 in, L = 42.528 in; nose 6.293 in to 2.694 in diameter, then 7.410 in flare to 3.150 in, cylinder to 41.157 in, **1.371 in boattail** to 3.040 in; four in-line fins, root 1.992, tip 1.213, exposed span 1.953, trailing edge unswept (leading-edge offset 0.779 in, 21.8 deg), t = 0.110 in, root LE at station 39.165, i.e. fin trailing edge exactly where the boattail starts. I assumed a tangent ogive nose and a conical flare (own assumptions). Bowshock (alpha = 3 deg secant, includes the body's crossflow lift) against the measured config 3 (body + 4 tails, roll 0):

| Mach | CNalpha data / Bowshock | x_cp data / Bowshock (cal from nose) |
|---:|---|---|
| 0.60 | 6.59 / 6.26 (-5 %) | 9.89 / 8.49 (-1.40 cal) |
| 0.90 | 7.19 / 6.73 (-6 %) | 10.13 / 8.81 (-1.32) |
| 1.18 | 8.59 / 9.74 (+13 %) | 10.56 / 9.97 (-0.59) |
| 1.70 | 6.22 / 6.68 (+7 %) | 9.12 / 8.59 (-0.53) |
| 2.36 | 5.27 / 5.22 (-1 %) | 7.69 / 7.43 (-0.26) |
| 2.86 | 4.87 / 4.69 (-4 %) | 7.24 / 6.82 (-0.42) |
| 3.95 | 4.49 / 4.09 (-9 %) | 6.43 / 5.94 (-0.49) |

Body-alone (config 6, small nose): measured CNalpha 2.23 / 2.31 / 2.55 / 2.96 / 3.26 / 3.18 / 3.50 and x_cp 3.40 / 3.44 / 3.66 / 3.91 / 3.80 / 3.86 / 4.22 cal at Mach 0.60 / 0.90 / 1.18 / 1.70 / 2.36 / 2.86 / 3.95; Bowshock at alpha = 3 deg: 2.57 / 2.57 / 2.69 / 2.84 / 2.84 / 2.84 / 2.84 with x_cp 2.47 / 2.47 / 2.68 / 2.92 / 2.92 / 2.92 / 2.92. **Two things stand out: (1) the centre of pressure of the whole tail rocket is too far forward by 0.3-0.5 cal supersonically and 1.3-1.4 cal subsonically; (2) a 4-fin tail rocket with the fin trailing edge 1.371 in from the base has its measured fin increment (config 3 minus config 6) centred at 13.2 cal (Mach 0.6), 13.3 (0.9), 13.5 (1.18), 13.8 (1.70), 14.0 (2.36), 13.6 (2.86), 14.2 (3.95), i.e. at or up to 0.7 cal behind the base plane (13.5 cal), which a lift on the fins alone cannot do** (the fin root LE is at 12.4 cal, TE at 13.1 cal): the load increment includes carry-over onto the afterbody and the flow behind it. Chart 14(a) puts afterbody carry-over at 1.2-1.4 root chords from the root leading edge for X 1.0-1.4. A subsonic check with `K_fb = 1+tau = 1.446` (tau = 0.446 here) gives the fin increment 3.69 per rad against the measured 4.36 (-15 %): the data want a factor of about 1.71, between `K_W(B)` (1.40) and the slender-body total `(1+tau)^2 = 2.09`, i.e. only about a quarter of the slender-body carry-over `K_B(W)` is realised for this short-afterbody tail even at Mach 0.6 [numbers mine; geometry assumptions as above].

## D. Fin-fin interference and the number of fins

| Source | Content | Access |
|---|---|---|
| **Barrowman 1967** (NASA/TM-2001-209983, https://ntrs.nasa.gov/citations/20010047838, opened) | method is for "three or four fins" only; `K_T(B)`, `K_B(T)`, `k_R(B)` (roll damping interference) from slender-body theory (his eqs. 3-96, 3-98, 3-122); validated on the Aerobee 350 tunnel data: max deviation CNalpha 7.83 %, CP 1.18 %. | free |
| **Niskanen 2009** (https://openrocket.sourceforge.net/thesis.pdf, opened) eq. 3.54 | for N > 4 "fin-fin interference causes the normal force to be less than that estimated by eq. 3.52. According to reference [23, p. 5-24] the normal force coefficients for six and eight-fin configurations are 1.37 and 1.62 times that of the corresponding four-fin configuration; five and seven interpolated": `CNalpha_N / CNalpha_1 = 2.37, 2.74, 2.99, 3.24` for N = 5, 6, 7, 8 (so Bowshock's `fin_fin_factor` 0.948/0.913/0.854/0.81 are these divided by N/2; 0.75 beyond 8 is Niskanen's guess, "data is not available"). He also gives N = 3: `1.5 (1 - 0.15 cos^2(3 theta/2))` and N = 4: `2.0 (1 - 0.06 sin^2(2 theta))` (roll-angle theta = 0 with one fin into the lateral flow), from Pettis [20] and Ferris NASA TN D-4013 [21]. | free |
| **MIL-HDBK-762 (MI)**, *Design of Aerodynamically Stabilized Free Rockets*, US Army Missile Command, 1990, p. 5-24 (the source of 1.37 and 1.62) | [UNVERIFIED: not opened; cited by Niskanen]. It is the 1990 revision of AMC Pamphlet AMCP 706-280 (the free-rocket design handbook) [INFERENCE]. | not found online by me |
| **W. Pettis**, *Aerodynamic Characteristics of Multiple Fins of Rectangular Planform on a Body of Revolution at Mach Numbers of 1.48 to 2.22*, RD-TM-67-5, US Army Missile Command, 1967 | MEASURED: four and eight rectangular fins; 4 fins lose about 6 % at 45 deg roll at Mach 1.48; the 8-fin rocket is independent of roll (Niskanen's reading). | [UNVERIFIED: not opened] |
| **Moore, McInville & Robinson**, *A Simplified Method for Predicting Aerodynamics of Multi-Fin Weapons*, NSWCDD/TR (March 1999), DTIC ADA361829, DOI 10.21236/ada361829; also AIAA version "A Semiempirical Method for Predicting Multifin Weapon Aerodynamics" (2000) | MODEL: Euler-code study of 4, 6, 8 fins over Mach and alpha and aspect ratio; table of coefficients relative to the 4-fin cruciform; slender-body theory gives 1.5 (six fins) and 2.0 (eight fins) times the four-fin normal force; the empirical values are lower; "worked well at all conditions where data was available", but "additional data at higher angles of attack on six- and eight-fin configurations is needed". | abstract at https://www.semanticscholar.org/paper/4e2dcdaa4a26f73be65eb28b7a03aa1e5fdde68b (read); the report PDF returned HTTP 403 at DTIC (not read) |
| **Henning**, NASA Memo 12-2-58L (1959), https://ntrs.nasa.gov/citations/19980228138 | MEASURED (free flight, Mach 1.4-3.2): six rectangular fins on slender bodies, CNalpha, Cmalpha, x_cp, damping; the closest published data to a 6-fin hobby rocket (from the LiftData inventory). | free |

**Reading.** Bowshock's `N/2 * f(N)` equals the MIL-HDBK-762 numbers exactly; the 4-fin value ignores the roll dependence of -6 % at the "x" position (Pettis, Ferris: Mach 1.48 and 0.6-1.2), and the 3-fin roll dependence of -15 % is not modelled (Niskanen's own model of it rests on one rounded-triangle body; "it is unknown how much of this is caused by the non-circular body"). The only published guarantee that Bowshock's N > 4 numbers follow measured data is Pettis; beyond 8 fins there is no data (Niskanen: 0.75 is "assumed"). Slender-body theory (Moore et al.) predicts a larger gain for 6 and 8 fins (x1.5, x2.0 against x1.37, x1.62), so the fin-fin loss is a viscous/finite-span effect that depends on aspect ratio; Bowshock's single factor is the average over Pettis's rectangular fins.

## E. Non-linear alpha behaviour up to about 20 degrees

- **Rep. 1307 itself is a small-angle theory** (Conclusions item 4: "the nonlinear effects of angle of attack on center-of-pressure position and lift can be as important as those of Mach number"; Figs. 36-37 show the CP moving forward with alpha in the experiments).
- **Interference factors depend on alpha.** J. N. Nielsen, *The Present Status and the Future of Missile Aerodynamics*, NASA TM-100063 (Jan 1988), https://ntrs.nasa.gov/citations/19880020389 (opened, 37 p.), section 4, summarising the Tri-service/NASA data base (cruciform fins, body 3.0-cal tangent ogive + cylinder, Mach 0.6-4.5, alpha to 45 deg, arbitrary roll): `K_W` and `K_B/K_W` extracted for Mach 2.5, 3.5, 4.5 and alpha up to 40 deg for seven planforms: "for small angles of attack K_W tends toward the slender-body value, but at high angles of attack it moves toward one or thereabouts. Thus the favorable body interference on the fins tends to disappear at high angles of attack for all Mach numbers"; "the values of K_B at low alpha tend generally toward the slender-body value of 0.55 or lower [for the data-base fin span of one body radius, tau = 0.5]... at high angles of attack (alpha about 20 deg) K_B tends to small values, indicating a loss of lift carryover from the fins to the body for Mach numbers from 2.5 to 4.5"; "these values pertain to the short afterbody lengths of the present configuration". Cross-flow Mach number `M sin alpha` correlates `K_W` for different Mach numbers (ref. 12 p. 509 in that memo). Source papers: J. N. Nielsen, *Supersonic Wing-Body Interference at High Angles of Attack with Emphasis on Low Aspect Ratios*, AIAA Paper 86-0568 (1986) [not opened]; D. J. Lesieutre, M. R. Mendenhall, S. M. Nazario, M. J. Hemsch, *Aerodynamic Characteristics of Cruciform Missiles at High Angles of Attack*, AIAA 87-0212, and NEAR TR-360 (1987, DTIC AD-A176503) [not opened]; M. J. Hemsch & J. N. Nielsen, *Extension of Equivalent Angle-of-Attack Method for Nonlinear Flow Fields*, J. Spacecraft & Rockets 22(3), 304-308 (May-June 1985) (equivalent-alpha method: the fin sees the body upwash as an additional local alpha, which makes the interference nonlinear) [not opened]; J. M. Allen, D. S. Shaw, W. C. Sawyer, *Analysis of Selected Data from the Triservice Missile Data Base*, J. Spacecraft & Rockets 27(1), 15-20 (1990) (AIAA 89-0478) [not opened]; K. A. Burns & K. D. Burns, *Development of an Improved Carryover Interference Method for Missile DATCOM*, AIAA 96-3395 (July 1996) [not opened].
- **Consequence for a model with constant `K` and Busemann growth.** Bowshock multiplies fin lift by `1 + (K3/K1) alpha^2` from Mach 1.5 and keeps `K_W(B) + K_B(W)` fixed to alpha = 20 deg; Nielsen's data base says the body interference on the fin decays toward 1 and the carry-over toward zero by alpha of about 20 deg (supersonic, short afterbody). Net effect on total fin-related CN at alpha = 10-20 deg is therefore an **over-prediction** from the interference (the fin sees `K_W` falling from 1.3-1.5 to about 1: a loss of 25-35 % of the fin lift at alpha = 20 deg, partly offset by the alpha-growth of the fin's own lift) [my arithmetic from the quoted trends, INFERENCE: not computed on a tabulated data set]. The measured data that could settle it, tabulated: Allen NASA TM-2001-210652 (12 fin planforms, fin balance on body and on flat plate, Mach 0.60-3.95, alpha to 30 deg: https://ntrs.nasa.gov/citations/20010020654, opened; the text layer's decimal points are garbled by OCR, so I could not extract numbers) and NASA TM-2005-213541 (4-tail in-line fins, alpha -2 to 22 deg, roll 0-90 deg, machine-readable ASCII tables; https://ntrs.nasa.gov/citations/20050160470).
- Fin stall: Barrowman/Niskanen cap at 20 deg; the fin-alone measurements in Allen TM-2001-210652 (flat plate) show the fin normal force peaking at alpha about 55 deg supersonically but "a sharp break at alpha = 25-30 deg" subsonically (Fig. 14(c) discussion).

## F. Recommendations (one per topic) with the expected change against what Bowshock does today

1. **Supersonic `K_B(W)` (replace the own-fit `w`).** Adopt Barrowman/Pitts-Nielsen-Kaattari's own no-afterbody planar-model value: `K_B(W)` from Chart 4(b) (table above) when `beta A (1+lambda)(1/(m beta)+1) > 4`, slender-body `K_B(W)` below; keep slender-body `K_W(B)`; put the carry-over at its own centre `(x/c_r)_B(W)` of Chart 14(b) (0.5 to 0.667 of the root chord from the root leading edge) and keep the roll moment on `K_W(B)` only (already so). Then add the **finite-afterbody** correction by integrating the planar model (eq. 23) up to the actual afterbody length (own algorithm built on the published model; Bowshock's Mach-box solver already computes the wing's pressure field on the same grid, so the carry-over onto a strip of half-width `r` behind the root is a by-product) and validate it against Arcas, the Basic Finner, TM-2005-213541 and Allen 2001. **Expected change** (mine, from section C): Arcas fins-on mean error 11.7 % -> about 4 %; Basic Finner 4.8 % -> about 10 % (it wants the afterbody chart); TM-2005-213541 untested; i.e. replaces a hidden fit by a cited curve with geometry dependence (lambda, sweep, `tau`, Mach), same net accuracy on the two data sets, and removes the Mach-5 behaviour of the fit (`w` -> 0 only as `1/x^2`).
2. **Subsonic `K_B(W)`.** Keep `K_fb = 1 + tau` for fins at the aft end (no afterbody), because the only tabulated tail data I could check (TM-2005-213541, fin trailing edge 1.4 in from the base) wants about a quarter of the slender-body carry-over at Mach 0.6; for fins with real afterbody add Barrowman's `K_B(T)` (eq. 3-98, slender-body total `(1+tau)^2`) with its centre from Chart 16 (about 0.2-0.25 of the root chord). **Expected change:** none for flush fins; up to `(1+tau)` = +25-45 % of the fin-related lift for fins ahead of a long afterbody (aft-ward move of the CP by about 0.1 cal of the combined lift).
3. **Fin root on a boattail / flare:** use the mean body radius over the root chord in `tau` (Rep. 1307, +-10 %) instead of the segment's full radius, and keep the boattail's own lift negative only for attached flow (Rep. 1307: little lift is lost with separation). **Expected change:** for the Arcas (fin LE 3.65 in from the base, boattail 1.81 in) a reduction of `tau` from 0.349 to about 0.31 and of the fin factor by about 2 % [INFERENCE, not run]; larger on deep boattails.
4. **Gap/cut-out:** no loss model for gaps under 1 % of the span (RM A55D08); for larger gaps apply the Dugan-Hikido slender-body loss only at alpha near zero and for gaps over 5 % of the span at Mach 1.4 (the only measured Mach number); otherwise state the limitation. **Expected change:** none for ordinary rockets.
5. **More than 4 fins and roll angle:** keep the MIL-HDBK-762 factors; add the measured roll dependence (4 fins: `1 - 0.06 sin^2(2 theta)`; 3 fins: `1 - 0.15 cos^2(3 theta/2)`) only if the flight model resolves the roll angle (it does not: `CROSSFLOW_ROLL` is fixed). **Expected change:** up to -6 % (4 fins "x") / -15 % (3 fins) of the fin lift at the unfavourable azimuth; zero at the favourable one.
6. **Wing-tail / canard interference:** implement Rep. 1307's one-vortex-per-panel downwash only if canard rockets or stacked fin sets become a supported product (eq. 45, Charts 5-7); nothing to do for single fin sets. **Expected change:** up to 35-40 % of the combination lift for canard configurations (the report's own estimate).
7. **Alpha dependence of the interference:** decay `K_W(B)` toward 1 and `K_B(W)` toward 0 with the cross-flow Mach number `M sin(alpha)` between alpha = 5 and 20 deg (Nielsen 1988 and the Tri-service data base), instead of constant interference plus Busemann growth; calibrate on Allen 2001 (decimals need re-OCR) and TM-2005-213541. **Expected change:** lower fin-related CN at alpha = 10-20 deg (my estimate -10 to -30 %), moving the CP forward with alpha as measured (Rep. 1307 Figs. 36-37; Arcas pitch-up, Spearman NASA TM-84599).

## G. Source list for this section (all opened unless marked)

1. Pitts, Nielsen, Kaattari, NACA Rep. 1307 (1957): https://ntrs.nasa.gov/citations/19930091008.
2. Nielsen, Kaattari, Anastasio, NACA RM A53G08 (1953): https://ntrs.nasa.gov/citations/19930093732 [title and snippets only].
3. Nielsen & Kaattari, *Method for Estimating Lift Interference of Wing-Body Combinations at Supersonic Speeds*, NACA RM A51J04 (31 Dec 1951): https://ntrs.nasa.gov/citations/19930086955 [text read: the origin of the planar model; shows the 1951 method over-predicts configurations "with no afterbody" which motivated Chart 4(b)].
4. Barrowman, NASA/TM-2001-209983 (1967): https://ntrs.nasa.gov/citations/20010047838.
5. Niskanen, M.Sc. thesis (2009): https://openrocket.sourceforge.net/thesis.pdf.
6. Dugan & Hikido, NACA TN 3224 (1954): https://ntrs.nasa.gov/citations/19930084145; Dugan, NACA RM A55D08 (1955): https://ntrs.nasa.gov/citations/19930088635.
7. Nielsen, NASA TM-100063 (1988): https://ntrs.nasa.gov/citations/19880020389.
8. Allen, NASA/TM-2001-210652 (2001): https://ntrs.nasa.gov/citations/20010020654 (states that Missile DATCOM "relies entirely on carryover factors derived from slender-body theory" while NSWCDD and MISSILE 3 use experimental data plus slender-body theory, and that factors derived from this data set were incorporated into an updated Missile DATCOM, ref. Burns & Burns AIAA 96-3395, and into M3HAX).
9. Allen, NASA/TM-2005-213541 (2005): https://ntrs.nasa.gov/citations/20050160470.
10. Vira & Fan, AIAA J. 20(8) (1982): https://ntrs.nasa.gov/citations/19820054401 [abstract only].
11. Moore, McInville, Robinson, DTIC ADA361829 (1999) [abstract only]; Lagerstrom & Graham, Douglas SM-13743 (1950); Lagerstrom & Van Dyke, Douglas SM-13432 (1949); Morikawa, J. Aero. Sci. 18(4) 217-228 (1951) and 19(5) 333-340 (1952); Spreiter, NACA Rep. 962 (1950); Nielsen & Pitts, NACA TN 2677 (1952); Nielsen, NACA Rep. 1252 (1956) [all cited from Rep. 1307's reference list, not opened].

---------------------------------------------------------------------------------------------------------------------------------

# Part 4: Damping derivatives, pitch (Cmq + Cm_alphadot) and roll (Clp) (slice report LiftDamping)

Scratch file of agent `LitLift.LiftDamping`. Labels: **MEASURED** (wind tunnel / free flight), **MODEL OUTPUT** (theory, CFD, other codes: never truth),
**[OWN CALC]** (my arithmetic in this session from the cited numbers), **[INFERENCE]**, **[UNVERIFIED]** (could not open the source).
Working copies of the PDFs/OCR I used: `/tmp/aero-research/damp/`.

---------------------------------------------------------------------------------------------------------------------------------
## 0. Conventions (they differ by a factor 2 between sources) and what Bowshock does now

| Source | pitch-rate normalisation | roll-rate normalisation | Evidence |
|---|---|---|---|
| Ballistic range DRDC/ARL (Dupuis, Bhagwandin & Sahu), AEDC, Missile DATCOM, Mikhail ARL-TR-846 | `q d/(2V)` | `p d/(2V)` | ARL-TR-6725 eq. 1-2 ("qD/2V"); MDATCOM 2011 manual sect. 4.3 ("q*LREF/2/V", "p*LATREF/2/V"); ARL-TR-846 eq. 1 ("with the 2 inserted"); Shelton 2018 eq. 16, 22 |
| ARL-TR-3007 (Danberg & Weinacht) slender-body relations | `q d/V` **[INFERENCE]**: its eq. 7, `Cmq+Cm_adot = -2 D^2 (x_cg-x)^2` and `CNalpha = 2 D^2`, only agree with my own slender-body derivation (below) if the normaliser is `qd/V` | - | factor-2 check, section P3 |
| Barrowman 1967 | `q Lr/(2V)` (eq. 3-114) | `p Lr/(2V)` (eq. 3-49) | `src/barrowman.txt` 3-49, 3-114 |

Moment coefficient everywhere: `Cm = M/(q_dyn S_ref d)`. Convert: `Cmq[qd/2V] = 2 Cmq[qd/V]`, `Clp[pd/2V] = 2 Clp[pd/V]`.

### Bowshock today (read, not run)
* **Pitch/yaw damping**, `aero/mod.rs:72-79` `NormalForce::damping_sum(cg) = sum_i CNalpha_i (x_i - cg)^2` (m^2), each component at its own CP station `x_i`
  (`model.rs:239-247`: `s0,s1,s2` accumulated in `each_component`; the fin set's CNalpha and CP are the Mach-dependent ones, so the sum is Mach-dependent).
  `flight/dynamics.rs:269-271`: `linear = 0.5 rho V A_ref damping_sum(cg) + jet`; `crossflow = 0.5 rho aero.crossflow_damping(cg, mach)`; `damp = linear + crossflow*|omega_lateral|`;
  moment `-damp * w_y`, `-damp * w_z` (line 275). So in `Cmq[qd/2V]` terms: `Cmq = -2 damping_sum / d^2`.
* `crossflow_damping` (`model.rs:260-263`) = `eta Cd_n sum A_strip |x-cg|^3` with `eta Cd_n` from `crossflow.rs:218` (1.2 times the finite-length factor); quadratic in rate (`|w| w`).
  Jet damping `p.jet = mdot (x_exit - x_cg)^2`.
* **There is no `Cm_alphadot` term and no pitch-rate/alpha-rate split**: only body rate `st.w[1], st.w[2]` enters; `alpha` is the instantaneous angle between body axis and relative wind
  (`dynamics.rs:236-243`), the normal force acts instantly (no downwash/wake lag). The "damping" the model produces is therefore strictly the quasi-steady strip term (Cmq) plus crossflow drag.
* **Roll**, `aero/mod.rs:82-92`, `model.rs:271-279`, `drag.rs:182-195`: `damping = -sum_fins N unit_lift CNalpha1_on_fin(mach, 0) A_ref arm2`, `arm2 = chord-weighted mean of (r+y)^2`
  over 32 strips (uniform spanwise lift slope), `CNalpha1_on_fin` = one fin's slope times `K_W(B)/(K_W(B)+w K_B(W))` (the part acting on the fin, `fin_lift.rs:164-168`), evaluated at alpha = 0.
  Moment `q (forcing + damping w_x/V)` (`dynamics.rs:274`). In `Clp[pd/2V]` terms: **`Clp = -2 N CNalpha1_on_fin arm2/d^2`**; `Clforcing/cant = N CNalpha1_on_fin arm/d`.
  So roll damping **is Mach dependent** (through the fin lift slope: Diederich <0.9, blend to Mach-box from 1.05), the arms are not; it is independent of alpha, spin rate and body-fin roll interference
  (no Barrowman `k_R(B)`); only fins on the core body count (`on_core`).
* Nothing in the code reads a measured damping value; `docs/aero-references.md` lines 87-90 cite Barrowman 1967, Mandell et al. 1973, Zipfel 2014, Jorgensen for these rows.

---------------------------------------------------------------------------------------------------------------------------------
## 1. PITCH DAMPING (Cmq, Cm_alphadot, their sum)

### Terminology that decides what a simulator needs
Linear model: `Cm = Cm_alpha alpha + Cmq (q d/2V) + Cm_adot (alphadot d/2V)`. Free flight and wind-tunnel decay/forced-oscillation tests measure only the **sum** `Cmq + Cm_adot`
(ARL-TR-6725 sect. 2: "difficult to experimentally and numerically compute the individual components ... the sum is computed; this is consistent with current practice";
Barrowman 1967 sect. 5.50: "There are no Cmq experimental data available ... a combination of the pitch damping derivative and a time lag derivative ... There is no way to separate the two effects").
For an oscillation about a straight flight path `alphadot = q`, so the sum is the physical damping; a 6-DOF with the body-rate term only (Bowshock) should use the sum as its `Cmq`.

### P1. Strip theory (Barrowman 1967; Mandell-Caporaso-Bengen 1973; Bowshock)
* **Citation**: J. S. Barrowman, "The practical calculation of the aerodynamic characteristics of slender finned vehicles", M.S. thesis, Catholic Univ. of America, March 1967 (NASA GSFC X-712-66-162 appendix).
  URL: http://mae-nas.eng.usu.edu/MAE_5900_Web/5900/USLI_2010/Flight_Mechanics/Barrowman.pdf (opened; local `src/barrowman.txt`). Mandell, Caporaso, Bengen, *Topics in Advanced Model Rocketry*, MIT Press 1973 **[UNVERIFIED: book not opened; only cited via `docs/aero-references.md`]**.
* **Equations** (Barrowman sect. 3.41, eqs. 3-108..3-115, re-derived): a component with normal-force slope `CNalpha_i` at station `x_i` sees `alpha_i = q (x_i - x_cg)/V`;
  `M = -(1/2) rho V^2 S sum CNalpha_i alpha_i (x_i - cg)`. Hence
  `Cmq[qd/2V] = -(2/d^2) sum_i CNalpha_i (x_i - x_cg)^2`, i.e. exactly `damping_sum`. `CNalpha_i` Barrowman's (incl. tail-body factor `K_T(B)`).
* **Validity**: small alpha; quasi-steady (no wake/lag); each component lumped at its CP. Same family as Niskanen's 'fin local incidence' and Missile DATCOM's panel "equivalent angle of attack" damping (P6).
* **Reported accuracy**: none for pitch damping; Barrowman states he has no data (see above). Aspirespace paper (R. Newlands, "Rocketry aerodynamics", 2016, https://www.aspirespace.org.uk/downloads/Rocketry%20aerodynamics.pdf, sect. "Aerodynamic damping"): lumping at component CPs "isn't nearly as exact as proper integration: the real aerodynamic damping may well be larger" (opinion, no data).
* **Use for rockets**: sum over nose, body transitions, fin sets, using the same CNalpha/CP as the static model. Hand computation for the Army-Navy/Basic Finner in P8 below.

### P2. Crossflow-drag damping only (Niskanen 2009 / OpenRocket)
* **Citation**: S. Niskanen, "Development of an open source model rocket simulation software", Helsinki Univ. of Technology, 2009, sect. 3.2.3. https://openrocket.sourceforge.net/thesis.pdf (local `src/niskanen.txt` lines 1378-1415).
* **Equations**: body strip `Cdamp = 0.55 l^4 r_t/(A_ref d) (omega^2/v0^2)`, fins `Cdamp = 0.6 N A_fin xi^3/(A_ref d) (omega^2/v0^2)` (`N` capped at 4), i.e. cylinder crossflow drag `Cd = 1.1` on `(omega xi)^2`. Quadratic in rate, **no linear term at all**.
* **Validity/accuracy**: "notable only at apogee ... only a rough estimate of its magnitude is required" (his words); no validation. Not a damping model for flight oscillations: OpenRocket therefore has essentially zero linear aerodynamic pitch damping. Bowshock (strip + crossflow) is already more complete.

### P3. Slender-body (apparent-mass) theory: Munk 1924, Bryson 1953, Sacks 1954, Wood & Murphy 1955, Nielsen 1960
* **Citations**: M. M. Munk, NACA Rep. 184 (1924); A. E. Bryson Jr., "Stability derivatives for a slender missile with application to a wing-body-vertical-tail configuration", J. Aeronaut. Sci. 20(5):297-308 (1953) (citation verified in ARL-TR-3007 ref. 14 and ARC C.P. 664 ref. list, https://reports.aerade.cranfield.ac.uk/bitstream/handle/1826.2/677/arc-cp-0664.pdf, body of Bryson **[UNVERIFIED: paper not opened]**);
  A. H. Sacks, "Aerodynamic forces, moments and stability derivatives for slender bodies of general cross section", NACA TN 3283 (1954) https://ntrs.nasa.gov/citations/19890067877 (found, not read); R. M. Wood & C. H. Murphy, J. Aeronaut. Sci. 22(12):870 (1955) **[UNVERIFIED]**;
  J. N. Nielsen, *Missile Aerodynamics*, McGraw-Hill 1960, ch. 10 pp. 363-371 (page range from ARL-TR-3007 ref. 15) **[UNVERIFIED]**.
  Read: J. E. Danberg & P. Weinacht, "An approximate method for pitch-damping prediction", ARL-TR-3007 (2003), DTIC ADA417242, https://archive.org/download/DTIC_ADA417242/DTIC_ADA417242.pdf (scanned; I OCR'd it, `damp/danberg.txt`; equation images checked).
* **Equations** (own derivation from `dN/dx = rho D/Dt[m'(x) w]`, `w = V alpha - q (x_cg - x)`, `m' = rho*pi*(local effective radius)^2`; wing-body `m' = rho pi (s^2 - r^4/s^2)`, Jones/Spreiter):
  `Cm_alpha_dot` and `Cmq` separately contain a volume-moment term `I = int m'(x)(x_cg-x)dx` that **cancels in the sum**:
  `Cmq + Cm_adot = -(4/d^2)(m'_b/(rho S_ref)) (x_base - x_cg)^2` per `qd/2V` (= `-2 Dhat^2 (x_cg-x)^2` per `qd/V`, ARL-TR-3007 eq. 7, `Dhat = D_base/d`),
  `CNalpha = 2 m'_b/(rho S_ref)` (ARL eq. 1) hence **sum rule `Cmq + Cm_adot = -CNalpha (x_cg - x_end)^2` per `qd/V` (ARL eq. 16, derived there from Sacks's relations with the *actual* normal-force slope)**.
  Decomposition (ARL eqs. 12-15): `Cm_adot = int (x_cg-x) CNalpha(x) dx`, `Cmq = Cm_adot - C2m_alpha`, `C2m_alpha = int (x_cg-x)^2 dCNalpha/dx dx` (the Barrowman strip sum). With a single lift lump at CP (lever `a`) and base lever `L`: `Cmq = -(a^2+L^2)/2 * CNalpha`, `Cm_adot = -(L^2-a^2)/2 * CNalpha` (per `qd/V` units of this paragraph) **[OWN CALC from ARL 12-16]**.
  Meaning: the strip sum (`a^2`, lift at its CP) is only the `C2m_alpha` part; the wake momentum leaving at the base adds the `L^2` term. Sum rule: all lift counted at the **end station** (body base; for a lifting surface its trailing edge), not at the CP.
* **Validity**: slender (beta*AR small), potential flow; for fins ahead of the base the potential-flow trailing-edge relaxation cancels the fin's net contribution (unphysical for real flow with Kutta condition), so apply the rule with `x_end` = trailing edge of the aft-most lifting surface **[INFERENCE]**.
* **Reported accuracy**: ARL-TR-3007 abstract: slender-body theory alone is "qualitative" (fails for carry-over lift, ">30% of the normal force"); with CFD-derived correlation functions G(x) the sum is matched with rms 9-11% for body-alone shapes (ogive/cone cylinders, M 1.3-5, L/D 5-20; max error 25%); the slender relations with the *true* CNalpha were not accuracy-quoted separately.
* **Use for rockets**: needs only total `CNalpha(M)` (Bowshock has it), `x_cg`, and the trailing-edge station. Checked against data in P8.

### P4. Downwash-lag term `Cm_alphadot` of a tail behind a forward lifting surface (Glauert; DATCOM 7.4.4.2)
* **Citation/URL**: USAF Stability and Control DATCOM, Section 7 'Dynamic derivatives' (rev. 1970/78) https://www.holycows.net/datcom/Downloads/Section_7_Dynamic.pdf (opened; local `damp/datcom7.txt`), sect. 7.4.4.2; ARC C.P. 664 (Thomas 1963) sect. 3.4 ("Glauert's approximation, which considers only the time lag of the steady downwash").
* **Equation (DATCOM 7.4.4.2-a, structure)**: `Cm_adot = (Cm_adot)_WB - 2 [K_W(B)+K_B(W)]_T (CLalpha)_T (q_T/q) (S_T c_T^2/(S c^2)) ... (x_cg - x_T)^2 (d epsilon/d alpha)` per `q c/2V`; `d epsilon/d alpha` = downwash gradient of the *forward panel* at the tail.
* **Validity**: aircraft with a wing ahead of the tail, subsonic (supersonic charts only for specific wing-tail pairs, C.P. 664). For a rocket with fins only at the tail and no canard/wing the forward-surface downwash is zero, so this classical lag term is ~0; the missing damping in strip theory is the base/wake term of P3, not Glauert lag **[INFERENCE]**.
* **Accuracy**: not stated by DATCOM for this term (sample problems only).

### P5. USAF DATCOM (1978) Section 7, pitch damping of bodies, wing-body, wing-body-tail
* **Equations**: body (7.2.1.2-a): slender-body form built from `Cm_alpha,B`, body volume `V_B` and volume centroid `x_c`, referred to base area and length squared (OCR of the equation too poor to transcribe; same apparent-mass physics as P3), stated valid "throughout the transonic range", supersonic via `Cm_alpha` of sect. 4.2.2.1 (cones: Tobak & Wehrend NACA TN 3788). Wing (7.1.1.2-a): `Cmq|M=0.2 = -0.7 c_lalpha cos(Lc/4)[...]` (bracket garbled in OCR), "strictly applicable to aspect ratios between 1 and 6", **empirical factor 0.7** on the theory, Mach correction (7.1.1.2-b), transonic by interpolation (7.1.1.2-c) between M_cr and M=1.2, supersonic from charts 7.1.1.2-8..10k (Mach lines must intersect the trailing edge; tip Mach lines may not cross the remote half-wing). Wing-body (7.3.1.2) adds `[K_W(B)+K_B(W)]` factors; wing-body-tail (7.4.1.2) tail term with `q_T/q`.
* **Accuracy**: sample problems only; no systematic error figure in the section; "Experimental data should be used for the body pitching-moment-curve slope when available" (7.2.1.2). Aircraft-oriented; not for cruciform fins on slender bodies.

### P6. Missile DATCOM (Blake, AFRL-VA-WP-TR-1998-3009; 2011 revision AFRL-RB-WP-TR-2011-3071) and AP98/AP09 (NSWC)
* **URL**: 2011 manual https://archive.org/stream/DTIC_ADA548461 (`src/mdatcom11.clean.txt`: Table 29/35 methodology tables); 1998 guide http://mae-nas.eng.usu.edu/MAE_5900_Web/5900/USLI_2010/Flight_Mechanics/missile_datcom/Missile%20DATCOM%20Users%20Guide.pdf (found, not opened). AP98: DTIC ADA342842; AP09 (Moore & Moore): DTIC ADA475563 (`src/ap98.clean.txt`, `src/ap09.clean.txt`).
* **Methods (as stated in the manuals)**: MDATCOM Table 35 'Body-Fin Synthesis': dynamic derivatives by *equivalent angle of attack of each panel* (subroutines ALPEQ2, FDAMP, DAMP2, ref. AIAA 97-2280, W. B. Blake), body dynamic derivatives BDAMP; Table 29: body via slender-body theory. This is quasi-steady panel strip theory (P1 class) with MDATCOM's interference factors **[INFERENCE from the table; algorithm not opened]**.
  DAMP card: "Damping derivatives are NOT computed if PHI or BETA are non-zero" (zero-alpha, roll-position-symmetric only). AP98 sect. 2.2: "A similar process to subsonic LST is used to compute the dynamic derivatives of roll and pitch damping where the local AOA is assumed to be a function of either roll or pitching motion" (linear thin-wing/strip theory) and interpolation between 0.8 and 1.2 "similar to aircraft DATCOM"; AP09 adds nonlinear (alpha-dependent) roll/pitch damping and effective-radius rules for fins on boattails (sect. 2.5).
* **Accuracy**: AP09 qualitative: "the AP09 gives the correct initial trend of the data" for Modified Finner roll damping, over-predicts peak at M0.9, misses a sharp roll-damping rise at M1.3, alpha>25 deg (ap09 sect. 3.5). No dynamic-derivative error figure in MDATCOM manual. ARL-TR-6725 (below) rates the free-flight data itself as uncertain subsonic/transonic.

### P7. CFD (MODEL OUTPUT) and forced-oscillation wind tunnel (MEASURED) on the Army-Navy/Basic Finner
* **Citation**: V. A. Bhagwandin & J. Sahu, "Numerical prediction of pitch damping stability derivatives for finned projectiles", ARL-TR-6725 (Nov 2013), DTIC ADA592550, https://archive.org/download/DTIC_ADA592550/DTIC_ADA592550.pdf (opened, `damp/dtic_ADA592550.txt`); J. Spacecraft Rockets 51(5):1603 (2014). Shelton, Martin & Silva, "Characterizing aerodynamic damping of a supersonic missile with CFD", AIAA 2018, https://ntrs.nasa.gov/api/citations/20180006293/downloads/20180006293.pdf. Svorcan et al., OTEH 2024, https://scindeks-clanci.ceon.rs/data/pdf/proc-0018/2024/proc-00182400024S.pdf.
* **Geometry**: ANF: `d = 0.03 m`, 10 deg-half-angle cone 2.84 d + cylinder, four 1 d x 1 d fins (0.08 d thick at TE), L/D 10, CG 5.5 d from nose.
* **MODEL OUTPUT ARL-TR-6725 Table A-1** (RANS, planar pitching, `Cmq+Cm_adot` per `qD/2V`, alpha=0): M0.50 -428; 0.77 -480; 0.93 -494; 1.08 -478; 1.11 -454; 1.29 -440; 1.50 -420; 2.00 -342; 2.50 -289; 3.00 -249; 3.50 -220; 4.00 -193; 4.50 -174 (lunar-coning variant differs up to 40% near M1.1). AFF (clipped-delta, CG 4.8 d) Table A-2: -297 (M0.6), -355 (0.9), -338 (1.0), -342 (1.5), -319 (2.0), -289 (2.5).
* **Reported accuracy** (their words): "good to excellent agreement with experimental data in the high transonic and supersonic Mach regimes. In the subsonic and low transonic regimes ... less favorable ... free-flight test data uncertain ... large scatter ... different data sources showing significantly different results"; CFD is "about 115% larger in magnitude" than the DRDC free-flight multiple-fit point at M0.766, but above M1.3 "very good agreement". Svorcan 2024 (Fluent, M2.49): CFD `Cmq` -135/-139 vs AEDC experiment **-180 +/- 45** (error 20-25%), `Clp` -16.05 vs **-16.8 +/- 0.8**.

### P8. Check of P1 and P3 against measured ANF pitch damping **[OWN CALC]**
Data: DREV TM-9703 multiple-fit free flight (MEASURED; Table IX; also CFD column for context). Model inputs: nose CNalpha = 2 at `0.667 L_nose = 1.89 d`; fins by exact linear-theory rectangular-wing slope `CLalpha = (4/beta)(1-1/(2 beta AR))`, `AR_exposed = 1`, `K_W(B)(tau=1/3) = 1.284` and `K_B(W) = (1+tau)^2-K_W(B) = 0.493` faded with Bowshock's `w`, fin lift at `x = 9.5 d`; CG 5.5 d; base 10 d. Units `qd/2V`.

| M | CNalpha meas | Cmq+Cm_adot MEASURED | strip (components) | sum rule `-2 CNalpha (10-5.5)^2` (model CNalpha) | strip/meas | sum rule/meas |
|---|---|---|---|---|---|---|
| 1.83 | 11.78 | -378 | -283 | -373 | 0.75 | 0.99 |
| 2.375 | 10.52 | -307 | -230 | -306 | 0.75 | 1.00 |
| 2.72 | 9.01 | -336 | -206 | -276 | 0.61 | 0.82 |
| 3.15 | 8.69 | -260 | -184 | -248 | 0.71 | 0.95 |
| 3.73 | 8.32 | -240 | -162 | -221 | 0.68 | 0.92 |
| 4.30 | 7.74 | -247 | -147 | -201 | 0.60 | 0.82 |

Subsonic (Barrowman Mach-independent: nose 2 at 1.89 d, fin set `K_fb 4N(s/d)^2/(1+sqrt(1+(2 l_m/(c_r+c_t))^2)) = 8.84` at 9.25 d): strip **-301**, sum rule **-439**; CFD (MODEL) -428 (M0.5), -480 (M0.77). The DRDC free flight at M~0.77 is ~-223 (CFD is "115% larger") and is rated suspect by ARL.
Findings: (i) component strip theory is **25-40% low** at M 1.8-4.3 against free flight; (ii) the sum rule with the model's own CNalpha is within **+/-18% (mean 0.92)** over M 1.8-4.3 and within 3% of the subsonic CFD at M0.5; (iii) at M 1.08-1.29 the measured DREV values are -322/-487 (scatter; "dispersion in CMq", report sect. 5.1) and the slender rule over-predicts (-748/-740 using measured CNalpha 18.4). Single configuration (CG 5.5 d, fins at the base): treat the factor as supported, not calibrated.

### P9. Transonic behaviour
* ANF measured: |Cmq+Cm_adot| peaks in the low-supersonic range (DREV multiple fit -487 at M1.29, -322 at M1.08, single fits down to -500; ARL CFD peaks -494 at M0.93), then falls to about half by M4.3 (measured -247) or to 0.35 of the peak (CFD, -174 at M4.5). AFF CFD is nearly flat (-340) from M0.9 to 1.5.
* Counter-example: NACA RM L54D29 (C. T. D'Aiutolo, 1954, https://ntrs.nasa.gov/api/citations/19930088291/downloads/19930088291.pdf, MEASURED rocket-model free flight M 0.80-1.35) tailless delta-wing-body models were **dynamically unstable at transonic speeds** and "damping extremely low at subsonic and supersonic speeds". So no universal 'dip': tail-fin rockets show a transonic damping peak, wing-body shapes can lose damping. DATCOM gives no transonic Cmq beyond interpolation (7.1.1.2-c).
* Magnus/spin effects (ANF Cnp_alpha -330 at M1.3, spin-yaw instability at M1.25-1.38 with 2-4 deg cant; DREV sect. 7) are outside the axisymmetric model.

### Recommendation PITCH (one)
Replace the strip sum in `damping_sum` by the **Sacks/Bryson sum rule** `D = CNalpha_total(M) (x_end - x_cg)^2` (m^2; `x_end` = trailing-edge station of the aft-most lifting component, normally the body base/fin TE), i.e. `Cmq+Cm_adot[qd/2V] = -2 CNalpha (x_end-x_cg)^2/d^2`, keep the crossflow `|w| w` term (it is a different, large-amplitude effect) and the jet term. No new inputs; the code change is in `NormalForce` (needs `x_end`, which `ComponentAero` already has implicitly).
**Expected change vs now**: +30-37% supersonic (ANF layout with Bowshock-like component CNalpha), +46% subsonic (ANF, Barrowman CNalpha: -439 vs -301); typical tail-fin rockets (fin TE at the base, fins carrying most of CNalpha): +10-35% (3 in x 1.5 m: +15%; 4 in x 2.4 m: +34%; 6 in x 3.5 m: +10%, **[OWN CALC]** with plausible component lumps); larger when the body continues well aft of the fins (x_end ambiguity; then use fin TE and accept a smaller rise). Direction: pitch oscillations die faster, never slower. Evidence base: one configuration of free-flight data + CFD (see P8); validate on AFF and Terrier-class data before trusting beyond +/-20%.

---------------------------------------------------------------------------------------------------------------------------------
## 2. ROLL DAMPING (Clp) and roll forcing (Cl_delta) as it concerns damping

### R1. Barrowman/Niskanen chord-weighted strip theory (what Bowshock implements)
* **Citation**: Barrowman 1967 sect. 3.13-3.14, 3.42 (as P1); Niskanen 2009 sect. 3.3.1-3.3.3 (`src/niskanen.txt` 1488-1560).
* **Equations**: local incidence `alpha(y) = p (r+y)/V`; subsonic `Clp[pd/2V]` from `CNalpha0 (c r/(...))` strips; Niskanen eq. 3.69-3.71 `Cld = N CNalpha0 omega/(A_ref d v0) sum c_i xi_i^2 dxi_i`, trapezoid: `int c xi^2 dxi = (Cr+Ct)/2 r^2 s + (Cr+2Ct)/3 r s^2 + (Cr+3Ct)/12 s^3`; supersonic: sum of strip pressure coefficients (`Cld = N/(A_ref d) sum Cp_i c_i xi_i dxi_i`, eq. 3.72; non-linear in the helix angle). Barrowman 3-120..3-123: roll-damping tail-body factor `k_R(B)` (his tail-body interference for a rolling fin).
  Bowshock: `Clp[pd/2V] = -2 N CNalpha1_on_fin arm2/d^2`, `arm2 = (1/c_tot) int c (r+y)^2 dy` (identical to Niskanen's integral, expressed with the Mach-box/Diederich slope).
* **Validity**: small helix angle `p b/2V` (Barrowman sets `k <= 1e-3` for his linear derivative), uniform spanwise lift slope; at supersonic speeds real tip loss makes the outboard loading lower than strip theory.
* **Reported accuracy**: Barrowman sect. 5.30: roll damping vs the Basic Finner wind-tunnel/range data (Nicolaides, BuWeps TN-100A): **average deviation 5.68%** (M ~1-3); "No subsonic data can be found"; roll forcing vs Tomahawk tunnel data: 7.54% average, wind-tunnel accuracy ~5%, "the theoretical value at M = 1.5 is no good" (his forcing, not damping).

### R2. Slender-wing / slender wing-body theory (Lomax & Heaslet 1949; Adams 1951; Adams & Dugan 1952)
* **Citations**: H. Lomax & M. A. Heaslet, "Damping-in-roll calculations for slender swept-back wings and slender wing-body combinations", NACA TN 1950 (1949), https://ntrs.nasa.gov/citations/19930082627 (opened); G. J. Adams, "Theoretical damping in roll and rolling effectiveness of slender cruciform wings", NACA TN 2270 (1951), https://ntrs.nasa.gov/citations/19930083072 (found); G. J. Adams & D. W. Dugan, "Theoretical damping in roll and rolling moment due to differential wing incidence for slender cruciform wings and wing-body combinations", NACA Rep. 1088 (1952), https://ntrs.nasa.gov/citations/19930091085 (opened).
* **Equations** (Rep. 1088 pp. 6-7; reference area = horizontal-pair planform incl. the part masked by the body, `b` = total span, `A = b^2/S_h`, coefficient per `pb/2V`): planar slender wing `Clp = -pi A/32`; **equal-span cruciform `Clp = -A/(2 pi)`** (= 1.62 x planar, 16/pi^2); rolling moment per unit differential incidence both pairs deflected `Cl_delta = -0.254 A` (1.52 x planar); `Clp/Cl_delta = 0.627` (my division 0.159/0.254; ARL-TR-846 eq. 3 quotes "-0.627 (d/b0)", the dimensionally consistent reading in d-referenced coefficients is `0.627 b0/d`).
  Conversion to `d`-referenced `pd/2V`: `Clp_d = Clp_b S_h b^2/(S_ref d^2)`; **Basic Finner** (b = 3 d, S_h = 3 d^2, A = 3): `-0.477 x 34.4 = -16.4` (MODEL).
  Body effect: TN 1950 (triangular wing on cylinder, sect. 'Triangular wing with body'): damping "increased a maximum of about 1 percent at B = d/b = 0.28"; Rep. 1088 fig. 6: "the body has little effect on the damping moment up to lambda = d/b = 0.4"; ARC C.P. 664: "For a body diameter less than a quarter of the wing span, the interference effect can be ignored".
* **Validity**: `beta A` small (TN 1950: accuracy "increases as reduced aspect ratio decreases"), through-body reference area. **Accuracy**: not compared with data in these reports. Basic Finner measured `-18...-24` at M1.1-1.8 exceeds the slender value -16.4 (finite `beta A`), falls below it above M2.7 (R6).

### R3. Linear supersonic/subsonic wing theory with charts (DATCOM 7.1.2.2, 7.3.2.2, 7.4.2.2)
* **Citation**: DATCOM Section 7 (as P4), refs. Harmon & Jeffreys NACA TN 2114; Malvestuto, Margolis & Ribner NACA Rep. 970 (1950); Mangler ARC R&M 2888 (design charts from the RAeS Data Sheets) **[refs read in DATCOM list; not opened]**.
* **Equations**: subsonic (7.1.2.2-a) `Clp = (Clp/K)|CL=0` chart `f(A, beta A/K, tan Lc/4/beta)` times lift-slope ratio plus drag and dihedral increments; supersonic (7.1.2.2-d) `Clp = [Clp/(Clp)_theory...] * A` from charts 7.1.2.2-25a..e x thickness correction (fig. 7.1.2.2-27); wing-body (7.3.2.2-a) `Clp = (Clp)_W * [Clp/(Clp)_{d/b=0}](d/b, M normal to LE)` fig. 7.3.2.2-13, all per `pb/2V`, based on `S_w b_w^2`.
* **Validity (quotes)**: subsonic wing-body only `d/b <= 0.3`; "**There are no reliable methods for estimating the derivative Clp in the transonic region**" (7.1.2.2 B and 7.3.2.2 B); supersonic charts valid for supersonic leading edges and supersonic trailing edges; "for subsonic trailing edges the design charts will overestimate"; "roll damping is predicted quite accurately by the Datcom method when the wing leading edges are supersonic ... when sonic or subsonic ... considerably greater than that given by experiment" (tables 7.1.2.2-B/C); wing-body-tail 7.4.2.2: "**at transonic and supersonic speeds no generalized methods are available** for estimating the wing-body-tail rolling derivative". Body effect increases rapidly beyond `d/b = 0.3`. No numeric error bound beyond the tabulated comparisons.
* **Use for rockets**: aircraft-wing oriented (two panels, planar). A cruciform factor (`x 1.62` slender) is not in DATCOM; ordinary rocket fins (AR 0.5-2, taper, `beta A` ~ 1-3) sit partly in the "subsonic leading edge" regime where DATCOM over-predicts.

### R4. Empirical correlation of roll damping to roll forcing (Eastman; Bolz & Nicolaides; Mikhail)
* **Citations**: J. D. Nicolaides & R. E. Bolz, "On the pure rolling motion of winged and/or finned missiles in varying supersonic flight", BRL Rep. 799 (1952) / J. Aeronaut. Sci. 20(3):160-168 (1953), DOI 10.2514/8.2580 **[UNVERIFIED: not opened]**; A. G. Mikhail, "Roll damping for finned projectiles including wraparound, offset, and arbitrary number of fins", ARL-TR-846 (Aug 1995), DTIC ADA298617, https://archive.org/download/DTIC_ADA298617/DTIC_ADA298617.pdf (opened, `damp/dtic_ADA298617.txt`).
* **Equations**: steady spin `p d/(2V) = -Cl_delta delta/Clp`; Bolz & Nicolaides: `Clp/Cl_delta` is **invariant with Mach number** (ARL-TR-846 sect. 2.1); Eastman: **`Clp/Cl_delta = -2.15 (y_c/d)`**, `y_c` = axis-to-area-centre of one fin panel; wraparound factor `(l/h)^m`, `m = 0.1[1+M+(2/3)M^2]`; fast `Cl_delta = n CN_F2 y_c/d` (n canted fins, `CN_F2` one panel's normal-force slope incl. body-fin interference, from total minus body-alone).
* **Reported accuracy** (ARL-TR-846 tables 1-7, MEASURED data; note the correlation takes the *measured* `Cl_delta` as input, so it tests the ratio, not an absolute prediction): Terrier-Recruit M0.1-5.0 within 0.1-1%, HYDRA 70 mm (3 wraparound fins) within ~7%, GSRS within ~15% (M0.7 data 17% above the correlation, "higher than expected"), M829 (6 fins) -11 to +22%, Basic Finner (BRL, M1.6-2.7) within 3%; the largest deviation is for the wraparound HYDRA at M 1-2. Claimed valid 0.1 <= M <= 5 (subsonic, transonic, supersonic), any fin count, offset angle >= 45 deg.
* **Strip-theory consistency [OWN CALC]**: strip theory gives `Clp/Cl_delta = 2 arm2/arm` in `[pd/2V]` units. Rectangular Basic Finner fin (r = 0.5 d, s = 1 d): `arm = 1.000 d`, `arm2 = 1.083 d^2` -> **2.17**, versus Eastman 2.15 (`y_c = 1`) and measured 2.05-2.11 (BRL Table 7). So Bowshock's damping/forcing ratio matches the data; the absolute level is carried entirely by the fin slope.

### R5. Body-alone and tail-body contributions
* Body skin friction (Charters & Kent relation, Murphy BRL Rep. 1216 sect. 5-6 'Experimental results', OCR `damp/murphy1216.txt`; equation images unreadable): derived here for a cylinder `Clp_body[pd/2V] = -(1/2) C_D,friction` (local surface speed `Omega r` tilts the skin-friction vector; `C_D,friction = 4 (l/d) Cf` on `A_ref`); for L/D 10 and `Cf ~ 0.003` this is `-0.06`, i.e. **0.3% of the fin value -20: negligible** **[OWN CALC]**. Murphy: "C_lp can be measured to an accuracy of better than 10 percent".
* Barrowman's `k_R(B)` (eq. 3-122) and the K_W(B) share: slender theory says the body changes Clp of the through-body wing by ~1% (TN 1950, Rep. 1088, d/b <= 0.3-0.4), but strip theory on *exposed* fins loses the masked inner area, which the wall-effect enhancement `K_W(B)` (1.28 at `r/(r+s) = 1/3`, Bowshock's own value) replaces **[INFERENCE]**; the data test below supports using `K_W(B)` for roll (without it strip theory is 9-21% **below** data at M 1.8-4.3).

### R6. Check of Bowshock-type strip roll damping against MEASURED data [OWN CALC]
Strip: `Clp = -2 N CNalpha1 arm2/d^2`, `CNalpha1 = CLalpha K_W(B) A_f/S_ref` with exact rectangular-wing `CLalpha = (4/beta)(1-1/(2 beta AR))` (valid for `beta AR >= 1`, stand-in for Bowshock's Mach box), `K_W(B)=1.284`, `N=4`, `A_f/S_ref = 1/0.7854`, `arm2 = 1.083 d^2` (Basic Finner geometry; BRL/DREV/NAVORD: 1 d x 1 d rectangular fins, d/b = 1/3).

| Source (MEASURED) | M | Clp meas [pd/2V] | strip | strip/meas |
|---|---|---|---|---|
| BRL range (Mikhail Tab. 7) | 1.59 / 1.75 / 2.25 / 2.68 | -25.0 / -25.0 / -19.5 / -18.4 | -27.3 / -25.7 / -21.1 / -18.2 | 1.09 / 1.03 / 1.08 / 0.99 |
| BRL `Cl_delta` (same shots) | 1.59-2.68 | 11.98 ... 8.71 | 12.6 ... 8.4 | 0.97-1.05 |
| DREV TM-9703 MF | 1.83 / 2.375 / 2.72 / 3.15 / 3.73 / 4.30 | -22.35 / -18.31 / -16.65 / -13.50 / -13.18 / -11.71 | -24.9 / -20.2 / -18.0 / -15.8 / -13.6 / -11.9 | 1.11 / 1.10 / 1.08 / 1.17 / 1.03 / 1.02 |
| NAVORD 6652 tunnel (x45.84 to d-ref) | 1.53 / 2.03 / 2.54 / 3.51 / 4.10 / 4.81 | -24.4 / -19.3 / -16.1 / -12.5 / -10.0 / -8.3 | -27.8 / -23.0 / -19.1 / -14.3 / -12.5 / -10.8 | 1.14 / 1.19 / 1.18 / 1.15 / 1.24 / 1.30 |
| AEDC ANF (Svorcan 2024) | 2.49 | -16.8 +/- 0.8 | -19.4 | 1.15 |

The NAVORD conversion factor `n A_p b^2/(S_ref d^2) = 4 x 9/0.7854 = 45.84` assumes `b` = 3 d overall span (its eq. defining `Clp` per `(pb/2V)`, `n A_p b`); the resulting numbers coincide with DREV/BRL within 10%, which supports the reading **[INFERENCE]**.
Result: strip theory with `K_W(B)` over-predicts supersonic `Clp` by **-1 to +17% vs free flight (mean +7%), +14 to +30% vs the wind tunnel** (which also reads ~10% below free flight, NAVORD sect. "Discussion"); roll *forcing* within +/-5%. Consistent with tip loss not captured by uniform-slope strip theory (outboard loading, large arm, is the part that is reduced).
Subsonic (weak data): NAVORD M0.22 `-0.34...-0.44` (x45.84: -15.6...-20.2, rising with spin rate) and M0.77 `-0.20...-0.38` (-9...-17), plotted, "strong dependency on roll rate at zero degrees angle of attack", helix angle at the tip of 3-7 deg at 50-130 rev/s; Helmbold-type strip estimate ~-21 to -22 (`CLalpha = 2 pi A/(2+sqrt(4+(beta A)^2))`, A=1) is 5-35% high at M0.22 and 25-135% high at M0.77 vs those curves. Treat subsonic fin `Clp` as +/-30%.

### R7. Mach dependence (MEASURED, all [pd/2V], d-referenced)
* Basic Finner free flight (DREV, MF): M1.08 -18.2; 1.29 -23.6 (single shot DA22 -29 at M1.38, "transonic peak"); 1.83 -22.4; 2.38 -18.3; 2.72 -16.7; 3.15 -13.5; 3.73 -13.2; 4.30 -11.7.
* Terrier-Recruit 4 flat fins, tunnel (ARL-TR-846 Tab. 4): M0.1 -44.8; 0.5 -48.2; 0.8 -53.2; 1.0 -58.6; **1.16 -63.9 (x1.43 of M0.1)**; 1.5 -59.6; 1.8 -49.2; 2.4 -32.5; 3.5 -25.4; 4.0 -23.4; 4.5 -17.4; **5.0 -12.7 (x0.28)**.
* HYDRA 70 mm 3 wraparound fins (Tab. 2): M0 -5.6, 0.9 -6.4, 1.3 **-8.15 (x1.46)**, 2.2 -7.1, 3.0 -6.0. AF 2.75 in folding fin (Tab. 6): M2.5 -34.2, 3.0 -27.0, 3.5 -22.5, 4.0 -19.0. GSRS (Tab. 5, 4 flat fins, 4 deg boattail): -3.7 (0.7), -3.5 (0.9), -2.85 (1.2), -3.1 (1.3), -3.7 (1.5), -3.85 (2.0), -3.0 (3.0) (non-monotonic, scatter).
* Reading: `Clp` follows the fin lift slope: ~+40-45% transonic peak (M1.15-1.4) over the incompressible value, falling with `beta` to about 0.3-0.5 of the peak at M4-5. Bowshock's fin slope has the same shape (Diederich up, Mach box from 1.05) **[INFERENCE; not run]**, so Mach shape is expected right; the 0.9-1.05 quartic blend is the part with no data check (DATCOM: no reliable transonic method; NAVORD 6652 has no transonic point).
* Angle of attack: Clp *increases* with alpha (NAVORD figs 3-6: M2.54 up to 10 deg "increases less than 7% with roll rate"; M4.10 0.215 at 0 deg rising with alpha); AP09 gives a nonlinear model; Bowshock keeps the alpha=0 value (fine for the few-degree flight angles).

### Recommendation ROLL (one)
**Keep chord-weighted strip theory with the Mach-dependent on-fin lift slope (no change in structure).** It reproduces the measured `Clp/Cl_delta` (2.17 vs 2.05-2.15) and, with `K_W(B)` and exact supersonic lift slopes, free-flight `Clp` to -1...+17% above M1.6 (R6). Only refinement worth making: a supersonic tip-loss knock-down so that damping uses the spanwise loading of the same Mach-box solution (`alpha(y) = p(r+y)/V`) instead of a uniform slope; **expected change -5 to -12% in `Clp` at M1.6-4.3 for AR ~ 1 fins, ~0 subsonic**, i.e. smaller spin-down damping, and the equilibrium spin-per-cant is **unchanged** if forcing gets the same knock-down (helix angle `p d/2V = delta (arm/d)/(2 arm2/d^2)` is Mach- and lift-independent by R4). Add a regression target set (R6/R7) rather than a new method; no data exist to adjust the 0.9-1.05 blend.

---------------------------------------------------------------------------------------------------------------------------------
## 3. Body crossflow damping and the combined effect
* Bowshock adds `0.5 rho eta Cd_n sum A|x-cg|^3 |w| w` (Zipfel-type strip drag, `Cd_n` = 1.2 subcritical; `model.rs:254-263`, `crossflow.rs:213-220`). Same physics as OpenRocket's only term (P2: `Cd = 1.1`, `0.275 rho r l^4 omega^2`).
  Its size relative to the linear term: linear `c_lin = 0.5 rho V S sum` (N m s), quadratic `c_q |w| = 0.5 rho (eta Cd_n) sum A|x-cg|^3 |w|`; they are equal at `|w| = V S sum/(eta Cd_n sum A|x-cg|^3)`. **[OWN CALC]** for a 4 in x 2.4 m rocket (S = 8.1e-3 m^2, strip sum 7.9 m^2 from the lumps of section 1 recommendation, body planform 0.1 m x 2.4 m, CG 1.5 m, `eta Cd_n ~ 1`): `sum A|x-cg|^3 ~ 0.15 m^5`, crossover `|w| ~ 0.43 V` rad/s, i.e. 72 rad/s at M0.5 (never reached) but 8 rad/s at 20 m/s: the crossflow term dominates only when the rotation-induced crossflow at ~1 m from the CG is comparable to the airspeed (apogee flips, tumble at low speed; Niskanen's observation), not for the 1-3 deg weathercocking oscillation (`w ~ 0.1-0.5 rad/s`), where the linear term (P1/P3) is the damping.
* Pitch damping ratio `zeta = c/(2 sqrt(K I))` with `c = 0.5 rho V S sum`, `K = q S CNalpha (x_cp - x_cg)`: `zeta` is **independent of air speed and scales as `sqrt(rho)`** (Apogee Rockets newsletter 197 states the same independence). Example **[OWN CALC]** (the toy rocket of section 4): 15 kg, `I = 9 kg m^2`, d = 0.1 m, `CNalpha` 14 (fins 12 at 0.45 m aft of CG, nose 2 at 0.95 m forward, CP 0.25 m = 2.5 cal aft), strip sum 4.2 m^2, M0.5 sea level: `omega_n = 7.0 rad/s (1.1 Hz)`, **`zeta = 0.025`** (amplitude ratio 0.86 per cycle: lightly damped, as Aspirespace also states for HPR); at 10 km `zeta` x 0.58.

---------------------------------------------------------------------------------------------------------------------------------
## 4. What the simulator needs; is damping first order for dispersion? [OWN CALC / INFERENCE]
Toy planar (x-z) rigid-body flight, **not Bowshock**: 15 kg -> 11.5 kg, 1500 N for 3 s, `Cd0 = 0.5` + `CNalpha alpha^2`, `CNalpha` 14 (fins 12 @ 0.45 m aft of CG, nose 2 @ 0.95 m forward), `I = 9`, rail exit at 25 m/s, constant crosswind plus gust step at 2 s, linear pitch damping `0.5 rho V S sum` scaled 0 / 1.0 / 1.5 (script `/tmp/aero-research/damp/toy.py`):

| Scenario | apogee (damp 0 / 1 / 1.5), m | downrange (0 / 1 / 1.5), m | apogee change 1 -> 1.5 |
|---|---|---|---|
| 5 m/s wind + 3 m/s gust | 3414.9 / 3416.9 / 3417.8 | -425 / -413 / -407 | +0.03% (+0.9 m), drift 6 m |
| 10 m/s + 6 m/s gust | 3315.9 / 3323.6 / 3327.1 | -830 / -808 / -797 | +0.11% (+3.5 m), drift 11 m |
| 3 deg initial pitch, no wind | 3442.9 all | 214 / 215 / 216 | 0 |
| 10 m/s + 6 m/s + 3 deg | 3351.4 / 3358.5 / 3361.8 | -632 / -607 / -595 | +0.10%, drift 12 m |

Conclusions: a 50% error in linear pitch damping changes apogee by **<= 0.11%** and wind drift by **~1.5%** in this toy; removing damping altogether costs 0.25-0.4% apogee and ~3-4% drift. Damping is **second order for apogee and small for drift** (drag from `CNalpha alpha^2` is the only coupling to apogee; the decay time is `1/(zeta omega_n)` ~ 6 s here). It matters in (1) **weathercocking transients** after rail exit/gusts and after burnout in thin air (`zeta ~ sqrt(rho)`), (2) **roll-pitch resonance** where the pitch mode's damping sets how wide/dangerous the resonance is (Bowshock only flags it; Murphy BRL 1216 treats the damping exponents of the two modes: for a non-spinning missile `lambda = -(rho S/2m)[CNalpha - CD - (m d^2/I)(Cmq+Cm_adot)]`-type, in the `qd/V` normalisation of that notation **[UNVERIFIED against its exact notation]**; nutation/precession split by spin), (3) post-apogee tumble (crossflow term), (4) staging/separation transients. For roll: damping fixes the spin-down time `tau = I_x/|dL/dp|`, `dL/dp = (1/4) rho V S d^2 Clp`; example M0.9 sea level, 15 kg, `I_x = 0.025`, `Clp = -20`: `tau ~ 0.17 s` (quasi-static spin), ~1.7 s at 30 m/s, so spin follows the cant moment almost instantly except at launch speeds; the *equilibrium* spin depends on the forcing/damping ratio only (R4), which is what the resonance flag uses: an error in absolute fin lift cancels, an error in the ratio (strip 2.17 vs data 2.05-2.15, <= 6%) moves the spin by the same fraction. A +/-15% error in `Clp` *with the forcing held fixed* would move the equilibrium spin by +/-15%, i.e. shift when the spin crosses the pitch frequency (the dispersion event), while apogee is untouched.
For a 3-DOF point-mass model the damping is irrelevant (no attitude); in 6-DOF it affects only attitude-driven quantities (drag via alpha, drift).

---------------------------------------------------------------------------------------------------------------------------------
## 5. Measured datasets
| # | Config | Mach | Quantity | Access | Tabulated? |
|---|---|---|---|---|---|
| 1 | Basic Finner (10 deg cone, 4 rectangular 1x1 cal fins, d 30 mm, CG 5.5 cal), DRDC Valcartier free flight, 26 shots, cants 0/2/4 deg: A. D. Dupuis & W. H. Hathaway, "Aeroballistic range tests of the Basic Finner reference projectile at supersonic velocities", DREV-TM-9703 (Aug 1997) | 1.05-4.5 | CNalpha, Cma, **Cmq(sum)**, Cnp_alpha, **Clp**, Cl_delta, MF and SF | https://apps.dtic.mil/sti/tr/pdf/ADA636861.pdf (opened via https://dn790006.ca.archive.org/0/items/DTIC_ADA636861/DTIC_ADA636861.pdf); Tables VII-X, figs 13, 15, 16 | **Yes** (Table IX MF below), SF Table VIII |
| 2 | Same, wind tunnel spin decay: F. J. Regan, "Roll damping moment measurements for the Basic Finner at subsonic and supersonic speeds", NAVORD Rep. 6652 (20 Mar 1964) | 0.22-4.81 (+alpha to 90 deg subsonic) | Clp | https://archive.org/download/DTIC_AD0600975/DTIC_AD0600975.pdf (DTIC AD0600975) | Table 2 supersonic alpha=0; subsonic and alpha plotted |
| 3 | Seven configurations (Basic Finner BRL 1948-49, Terrier-Recruit, HYDRA-70 MK66, GSRS, AF 2.75 in, BRL research projectile, M829): Mikhail ARL-TR-846 | 0.1-5.3 | Clp, Cl_delta | https://archive.org/download/DTIC_ADA298617/DTIC_ADA298617.pdf | **Yes** Tables 1-7 |
| 4 | Army-Navy Finner (L/D 10, 2.836 d cone, D x D 0.1 d wedge fins), AEDC forced oscillation (Uselton & Uselton, AEDC-TR-75-43, 1975, M 1.96, alpha -15..90 deg) and free-spin roll (Jenke, AEDC-TR-76-58, 1976, M 0.2-2.5; roll data quoted at M2.49) | 1.96 / 0.2-2.5 | Cmq(sum), Clp vs alpha | via Shelton 2018 (NTRS 20180006293, figs 6, 7, 10; Table 1 conditions) and Svorcan 2024 (Tables 1-2: -180 +/- 45, -16.8 +/- 0.8) | reports **[UNVERIFIED, not opened]**; derived values quoted |
| 5 | Basic Finner, BRL range: L. C. MacAllister, BRL Rep. 934 (1955) (non-rolling finned cone-cylinder, Cmq, Cma); Nicolaides & Bolz BRL Rep. 799 (1952) (Clp, Cl_delta) | 1.0-2.5 | Cmq, Clp | AD068959 (NTIS) **[UNVERIFIED]**; reproduced in DREV-TM-9703 fig. 17 ("agreement is excellent") and ARL-TR-846 Tab. 7 | Tab. 7 yes |
| 6 | ANF/AFF free-flight single/multiple fits DRDC and AFRL ARF, plotted in ARL-TR-6725 figs 7, 13, 16-19 (large scatter near M1) | 0.5-4.5 | Cmq+Cm_adot | https://archive.org/download/DTIC_ADA592550/DTIC_ADA592550.pdf | plotted only (CFD tabulated, MODEL) |
| 7 | Tailless delta wing-body rocket models, pulse-rocket pitch oscillation (NACA RM L54D29) | 0.8-1.35 | damping factor, `Cmq+Cm_adot` | https://ntrs.nasa.gov/api/citations/19930088291/downloads/19930088291.pdf | plotted |
| 8 | Langley PARD rocket models, roll damping of wings via canted nozzle, e.g. RM L50D24 https://ntrs.nasa.gov/api/citations/19930086325/downloads/19930086325.pdf, RM L51A16, RM L57C21 | 0.6-1.0 (L50D24) | Clp of wings | NTRS | **[UNVERIFIED]**: listed by search, wing-alone, not rocket fins |
| 9 | Sounding-rocket static tunnel: NASA TN D-4013 (M0.6-1.2), D-4014 (M1.5-4.63) (Arcas-class vehicle), Cl_delta per degree cant | 0.6-4.63 | **Cl_delta only** (no Clp) | `src/ds/d4013.pdf`, `d4014.pdf`; https://ntrs.nasa.gov/citations/19670020050 | plotted |
| 10 | Model/HPR in-flight spin-down or pitch-oscillation data | - | - | **none found** (searched: web, NTRS, rocketry papers). Box, Bishop & Hunt (J. Aerosp. Eng. 24(1), 2011) only model thrust damping and fin-local incidence; no aerodynamic damping validation | - |

**DREV-TM-9703 Table IX (MF, MEASURED; CG 5.5 cal; Cma, Cmq, Clp per rad, Cmq/Clp in the `d/2V` normalisation)**:
| M | CNalpha | Cm_alpha | Cmq+Cm_adot | Clp |
|---|---|---|---|---|
| 1.077 | 18.47 | -52.65 | -322.4 | -18.16 |
| 1.293 | 18.27 | -50.97 | -487.4 | -23.57 |
| 1.832 | 11.78 | -27.98 | -377.7 | -22.35 |
| 2.375 | 10.52 | -18.90 | -306.5 | -18.31 |
| 2.718 | 9.01 | -15.20 | -335.5 | -16.65 |
| 3.147 | 8.69 | -12.46 | -260.1 | -13.50 |
| 3.734 | 8.32 | -9.53 | -239.8 | -13.18 |
| 4.300 | 7.74 | -7.85 | -247.0 | -11.71 |
Normalisation evidence: steady spin of the 4 deg-cant shot (DA22, M1.38) `p/V = 125 deg/m` (report sect. 7) reproduces `pd/2V = Cl_delta delta/|Clp|` only with the `2V` convention; DRDC `Cmq` is plotted against ARL's `qD/2V` CFD in ARL-TR-6725 directly. Two single fits (M4.127, M4.425) print `Clp = -12.000` exactly, apparently not fitted (Table VIII).

---------------------------------------------------------------------------------------------------------------------------------
## 6. Not found / not opened
* McCoy, *Modern Exterior Ballistics* (book, no free copy; used only through ARL reports); Mandell et al. 1973; Nielsen 1960 ch. 10; Bryson 1953 itself; Wood & Murphy 1955; Weinacht & Danberg AIAA 2003-5467; Tobak & Schiff NASA TR R-456 (1976, indicial/nonlinear dynamic derivative formalism, https://ntrs.nasa.gov/citations/19760007994, found, not read: relevant only for large-amplitude/history effects); BRL 799/934; AEDC-TR-75-43 and -76-58 originals; Missile DATCOM theory text for AIAA 97-2280 (only the methodology tables of the 2011 user manual).
* No published validation of linear strip damping for hobby/HPR rockets; no spin-down data for model rockets; no transonic roll-damping theory (DATCOM states none exists).
* Murphy BRL 1216 (DTIC AD0442757, https://archive.org/download/DTIC_AD0442757/DTIC_AD0442757.pdf, 237 p.) was only mined for the Charters-Kent body relation and conventions (OCR poor on equations); the damping-exponent formula quoted in section 4 is the standard linear-theory form, **[UNVERIFIED]** against that report's exact notation.

---------------------------------------------------------------------------------------------------------------------------------

# Part 5: Measured CNalpha / CP / damping datasets for finned bodies and recent validation papers (slice report LiftData)

Author: LitLift.LiftData. Scope: inventory of MEASURED data (wind tunnel = WT, free flight = FF, sounding rocket / real flight = RF) and of
published validation comparisons. Nothing here is copied from RASAero, OpenRocket or other programs; they appear only as MODEL comparisons.
"Opened" below means I downloaded the file and read the stated pages/tables myself (pypdf / archive.org full text / NTRS API); "[search]" means the
item was returned by a web or NTRS search and I read only the title/abstract; "[2nd]" means I am relying on a secondary write-up and have not
re-read the primary page; "[UNVERIFIED]" means I could not open it. Numbers marked "(mine)" are my own arithmetic on the cited table.
Working files (not part of the deliverable): /tmp/aero-research/data/.

Conventions to keep in mind when turning any of these into test fixtures
- CNalpha is per radian on the body cross-section (pi d^2/4) unless the report says otherwise (the NASA Langley reports and DREV all do).
- Centre of pressure from a pitching-moment slope: x_cp = x_mc - d * (C_malpha / C_Nalpha) (nose-up moment positive, x from the nose, moment axis x_mc).
- Several sources give x_cp "in percent body length from the nose" (Arcas). Convert with L/d.

---------------------------------------------------------------------------------------------------------------------------------------------
## 0. What Bowshock already uses (read from the repo: `crates/bowshock-reference/src/*.rs`, `crates/bowshock-sim/tests/validation_arcas_anf.rs`)

| Bowshock fixture | Source | Quantity | Note |
|---|---|---|---|
| `arcas.rs`, `arcas_stab.rs` | NASA TN D-4013 (Ferris, Mach 0.60-1.20) and TN D-4014 (Babb & Fuller, Mach 1.50-4.63) | CNalpha, x_cp, CA | digitised from plots (no tables in either report) |
| `anf.rs` | DREV-TM-9703 **Table VIII/IX, C_X0 only** (pooled Table IX values 0.585/0.484/0.435/0.373 at Mach 1.832/2.375/2.718/3.147); CNalpha and x_cp points are **digitised from Yayla 2021 (METU thesis) Figs 3.10/4.4**, i.e. a replot of DRDC TM 2002-136 / ARL-TR-6725 Fig. 5, +-3 % | CD0, CNalpha, x_cp | the DREV **C_Nalpha, C_malpha, C_mq, C_lp columns of Table IX are NOT used** |
| `yuska.rs` | NASA TN D-3182 (Yuska 1966), Mach 1.79-3.47 | CNalpha, x_cp/d, CA | digitised from Fig. 4/5 |
| `grm.rs` | AEDC-TR-75-125 (Gomillion 1976, Martin Generalized Research Model) **Test 1 only** (B4 + fin F13, AEDC 4T, Mach 0.8-1.3) | tabulated CN, Cm | table rows read from page images |
| `tp2005.rs`, `nose_validation.rs` | NASA TP-2005, Syvertson & Dennis, Stoney TR R-100, Sims SP-3004 | nose / afterbody | not finned-body lift |

Consequences: (i) there is **no measured damping dataset** (C_mq, C_lp) in Bowshock's tests today; (ii) Mach 3-5 finned-body CNalpha/CP is only the
Arcas (one fin set) and Yuska (to Mach 3.47); (iii) the tabulated supersonic data I found below (Allen 2005, AEDC-TR-75-125 Tests 3-4, DREV Table IX)
are all unused.

---------------------------------------------------------------------------------------------------------------------------------------------
## 1. Master inventory

Columns: ID | configuration | Mach | alpha | quantity | type | access | TAB (numbers tabulated in the report) or PLOT | notes / Bowshock use.
Access: all NTRS/DTIC/archive.org items below are free PDF. "ia" = archive.org full text of the DTIC scan (https://archive.org/details/DTIC_<AD number>).

### 1A. Tabulated and useful for a test file (finned body, Mach <= 5)

| ID | Configuration | Mach | alpha | Quantity | Type | Access | TAB/PLOT | Notes |
|---|---|---|---|---|---|---|---|---|
| **D1** DREV-TM-9703 | Basic Finner (BF): 10 deg half-angle cone (2.84 d) + cylinder, L/d 10, 4 square fins 1 d x 1 d, 0.08 d TE wedge, fins canted 2 deg, moment ref 5.5 d from nose | 1.077-4.30 (Table IX); shots 1.056-4.47 | small yaw (<= ~3 deg) | CX0, CNalpha, Cmalpha, **Cmq, Clp**, CNalpha3 ... (6-DOF fits) | FF (DREV spark range) | https://archive.org/details/DTIC_ADA636861 (opened, full text); apps.dtic.mil returned HTTP 403 to me | **TAB**: Table IX (multiple fits, PDF pp. 48-49), Table VIII (single fit per shot, PDF p. 44) | Bowshock uses only C_X0 from it. Numbers in section 2.1. Crown copyright? Report says approved for public release. |
| **D2** NASA/TM-2005-213541 (Allen 2005) + supplement | Body L/D 13.5 (D = 3.15 in, L = 42.528 in), small/large nose, 0 / short / long strakes, **4 in-line cruciform tail fins** (root 1.992, tip 1.213, exposed span 1.953 in, t 0.110 in), 7 configs, 1059 runs | 0.60, 0.90, 1.18 (8-ft TPT); 1.70-2.10, 2.36, 2.86, 3.95, 4.63 (UPWT) | -2 to 22 deg, roll 0-90 deg | CN, CA, Cm, Cl, Cn, Cy (6-comp) + 3-comp loads on all 4 fins | WT | https://ntrs.nasa.gov/citations/20050160470 (PDF opened, 115 p.); data CD-ROM zip https://ntrs.nasa.gov/api/citations/20050165156/downloads/20050165156.zip (opened) | **TAB, machine-readable**: `data-files/ASCII-tabulated` (2.5 MB, one block per run: ALPHA, DEL1-4, CNF, CAF, CPM, CRM, CYM, CSF, fin CNF/CHM/CBM) | Public use permitted (NTRS). My CNalpha/CP fits in section 2.2. Re 1.5e6/ft. |
| **D3** NASA/TM-2001-210652 (Allen 2001) | Body D 3.0 in, L 36 in, 3-cal tangent ogive + cylinder; **12 fin planforms** (AR 0.67-6, taper 0 / 0.5, t/c 0.031-0.071, root 3 or 6 in), **one horizontal pair** on the body, plus fin-off body | 0.60, 0.90, 1.20 (8-ft TPT); 1.60, 2.00, 2.30, 2.96, 3.95 (UPWT) (Mach list counted by me from Table 4 headers) | -2 to 25 (subsonic) / 30 deg | CN, CA, Cm (body balance); fin CN, hinge moment, root bending (fin balances); fin-plate data | WT | https://ntrs.nasa.gov/citations/20010020654 (PDF opened, 305 p.) | **TAB**: Table 1 (geometry, PDF p. 18), Table 2 (reference quantities), Table 3 index, Table 4(a)-(kk) fin-body data PDF pp. 20-167 (body alone = 4(kk), pp. 164-167), Table 5 fin-plate data from printed p. 160 | Pitch plane is perpendicular to the fin pair (a "plus" tail seen with two fins). OCR text layer garbles decimals ("0 1229" = 0.1229, "i0" = 10): read digits from the image. |
| **D4** AEDC-TR-75-125 (Gomillion 1976), Martin Generalized Research Model | 5 bodies, 3 wings, **15 tail-fin configurations** (cruciform); Tests 1-2 AEDC 4T, Tests 3-4 Langley UPWT, Tests 6-7 NSRDC 7x10 | Test 1: 0.8-1.3; Test 2: 0.80-1.30; **Test 3: 2.36-4.63; Test 4: 2.36-4.63**; Test 5 (splitter plate fins): 1.50-2.16; Tests 6-7: 0.80-1.10; whole report 0.20-4.63 | -20 to 20 deg (abstract); Test 3 -4 to 24 at roll 0 and 45 deg; Test 4 -5 to 22 at roll 0 and -90 | CN, CA, Cm, fin loads | WT | vol. 1 https://archive.org/details/DTIC_ADB010053 (opened, narrative, Tables 1-13); vol. 2 https://archive.org/details/DTIC_ADB010054 (tabulated Appendices A-G, 1.2 MB OCR text) | **TAB** (Appendix A = Test 1, B = Test 2, C = Test 3, D = Test 4, E = Test 5, F = Test 6, G = Test 7) | Bowshock uses Test 1 B4+F13 only. **Tests 3 and 4 (Mach 2.36-4.63, three and six tail-fin configurations) are unused.** OCR unreliable: read table images (as `grm.rs` already does). |
| **D5** NASA TN D-4014 / TN D-4013 / TM X-1661 | Half-scale Arcas Robin (L/d 18.20) and bioscience Arcas (L/d 23.77): ogive nose, cylinder, boattail, 4 trapezoidal double-wedge fins (cant 0 and 2 deg) | D-4013: 0.60-1.20; D-4014: 1.50, 1.80, 2.30, 2.96, 3.96, 4.63; X-1661: 2.01 | -4 to 20 deg | CN, Cm, CA, Cl vs alpha; x_cp vs Mach (D-4014 Fig. 7) | WT | NTRS 19670020031 (D-4014, opened), 19670020050 (D-4013, [search]+opened first pages), 19680027037 (X-1661, opened) | **PLOT only** (no tables; D-4014 Fig. 5-7, 8-14) | Already used by Bowshock. D-4014 stated accuracy: CN +-0.03, Cm +-0.05, CA +-0.004, alpha +-0.1 deg, Mach +-0.015 (1.5-2.96) / +-0.050 (3.96-4.63). |

### 1B. Basic Finner and Army-Navy families (WT / FF), mostly damping and roll

| ID | Config | Mach | alpha | Quantity | Type | Access | TAB/PLOT | Notes |
|---|---|---|---|---|---|---|---|---|
| **D6** NAVORD 4516 (Shantz & Groves 1960) | BF | dynamic 1.58-3.24; static 1.58-3.86 | up to ~ 10 | **damping force and moment coefficients (free oscillation)**; CN, Cm slopes; x_cp | WT (NOL Supersonic Tunnel No. 1) | ia DTIC_AD0245560 (opened) | PLOT (CNalpha vs Mach Fig. 29, x_cp vs Mach Fig. 30, "maximum spread ~ 3 % of total length", dynamic Figs. 16-22) | compares with NOL and BRL range data |
| **D7** NAVORD 6652 (Regan 1964) | BF | 0.22-4.81 | 0-90 (4 Mach) | **roll damping C_lp** (free decay), spin-rate effects | WT | ia DTIC_AD0600975 (opened) | **TAB Table 2** (zero-alpha average C_lp coefficient at Mach 1.53/2.03/2.27/2.54/2.76/3.51/4.10/4.81 = 0.532/0.422/0.371/0.352/0.315/0.273/0.219/0.181 in NOL's convention: moment/(q A_panel b n) per pb/2V; convert x 45.84 to C_lp per pd/2V on pi d^2/4 [2nd]) | subsonic scatter large |
| **D8** BRL Report 711 (Bolz & Nicolaides 1949) | BF (thicker wedge fins) | 1.59-2.68 | roll only | C_lp, roll moment due to cant | FF (aeroballistic range) | ia DTIC_ADB202855 (opened) | TAB (Table V per [2nd]) | also the journal version J. Aero. Sci. 1950 |
| **D9** BRL Report 934 (MacAllister 1955) | "simple non rolling finned cone-cylinder" = BF | 0.975-2.47 | small | CD, CNalpha, Cmalpha per round | FF | ia DTIC_AD0068959 (opened) | TAB (round-by-round table; the text layer shows rows like 1.139/1.264 etc.) | C_Nalpha errors 4-5 % at some Mach, 20-56 % between Mach 1.01-1.08 [2nd] |
| **D10** AEDC-TR-76-58 (Jenke 1976) | BF and Modified BF | 0.22, 2.50 (BF); 0.6-2.5 (MBF) | 0-90 | roll damping, Magnus, static stability | WT (AEDC) | ia DTIC_ADA027027 (opened abstract) | PLOT | |
| **D11** ARL-TR-846 (Mikhail 1995) | many fin configs | 1.5-2.7 | - | roll damping review incl. BRL 711 numbers | review | ia DTIC_ADA298617 (title opened) | TAB (Table 7 [2nd]) | |
| **D12** DRDC TM 2002-136 (Dupuis 2002) | BF, 4 fins cant 2 deg; WT (DRDC trisonic) + FF | 0.5-4.5 (WT 0.496-4.101; roll 0 and 45 deg) | -10 to +10 | CNalpha, Cmalpha, CP (tabulated per run, 53 WT runs), range fits | WT + FF | Title/abstract [search]; PDF **not opened** (DRDC host did not answer; Wayback capture of cradpdf not found by me) -> **[UNVERIFIED]** location. Secondary read says tables 9-13 hold the numbers [2nd]. | TAB per [2nd] | Crown copyright, redistribution restricted per [2nd]; ARL-TR-6725 Fig. 5 replots it publicly |
| **D13** DRDC TM 2002-008 (Dupuis & Hathaway) | Air Force (Modified Basic) Finner: 2.5-cal ogive, L/d 10, 4 clipped-delta fins | 0.6-2.5 | | multiple-fit CNalpha etc. | FF | cited in ARL-TR-6725 ref. 28; PDF not opened -> **[UNVERIFIED]** | TAB per [2nd] | |
| **D14** AFATL-TR-81-87 (West 1981) | Air Force finner "generic missile": free-flight spark range vs WT | 0.6-2.5 | | | FF + WT | Cited in ARL-TR-6725 ref. 29; archive.org title search found nothing -> **[UNVERIFIED]** | ? | |
| **D15** BRL TN 902 (Roschke 1955); NOL Magnus report AD0101309 (1954) | 9-cal and 7-cal Army-Navy Spinner Rocket (ANSR, a spin-stabilised finned shape; geometry not read) | near sonic (TN 902); 0.29-2.46 (Magnus WT) | up to 20 | aerodynamic properties near sonic, Magnus force and moment | FF / WT | ia DTIC_AD0061551, DTIC_AD0101309 (abstracts opened) | TAB/PLOT unknown | ANSR is the low-damping reference model of Franzmann 2022 |
| Others (titles opened only) | NAVORD 6025 "Effect of fin cant and nose shapes on free spin of BF" (ia DTIC_AD0307473, alpha 0-90, 7 noses, 2/4/6 deg cant); AD0142815 (dynamic coefficients of BF by angular dynamic balance, 1957); AD0146516 ("static force coefficients of BF in fully wetted flow", 1957; probably a hydrodynamic test [INFERENCE]) | | | | | | | contents not characterised |

### 1C. NACA / NASA wing-body-tail, sounding-rocket and free-flight sets (mostly plotted)

| ID | Config | Mach | Quantity | Type | NTRS | TAB/PLOT / notes |
|---|---|---|---|---|---|---|
| **N1** NASA Memo 12-2-58L (Henning 1959) | **6 rectangular fins**, AR ~0.04 and ~0.02 per fin, bodies f.r. 12 and 18, nose f.r. 3.9 (Models text) | 1.4-3.2 (max Mach attained 5.54 / 5.03) | **CNalpha, Cmalpha, x_cp, Cmq / damping roots**, induced roll | FF (Langley PARD, pulse rockets, Nike booster) | 19980228138 (opened, 52 p.) | TAB: Table II (PDF p. 22: stability roots and CNalpha per pulse, e.g. model 1 CNalpha/deg 0.101 at Mach 2.92, 0.103 at 2.72, 0.096 at 2.57, 0.084 at 2.40, 0.105 at 2.17, 0.119 at 1.96); PLOT: Fig. 10 (CNalpha vs Mach), Fig. 15 (x_cp vs Mach, "remained constant"). Static-margin errors given in the report. Closest published data to a 6-fin hobby/HPR rocket I found. |
| **N2** NACA RM L57A31a (Lundstrom 1957) | cruciform AR-5 unswept tails (+ optional forward surfaces), f.r. 20 body, hemispherical nose | 1.7-2.4 | CNalpha, static and **dynamic stability derivatives (Cmq)** from pulse-rocket responses; pitch-plane CNalpha **much lower than yaw-plane** CNalpha (roll 5-10 rad/s) | FF | 19930089523 (opened, 41 p.) | PLOT; text: measured pitch-plane lift-curve slopes "in good agreement with potential-flow theory" |
| **N3** NACA RM SL54A13 (Bland & Purser 1953) | Bell MX-776 missile (cruciform wing/tail) | 0.6-1.56 | zero-lift **roll damping** | FF (sting-mounted rocket model) | 20050029431 (opened) | PLOT; Tables I-II = fin settings and geometry only |
| **N4** NACA RM L51D16 (Hopko) | rocket models, aeroelastic | transonic-supersonic | roll damping, rolling effectiveness | FF | 19680068649 [search] | title only |
| **N5** NACA TN 3795 (Nielsen, Katzen, Tang 1956; supersedes RM A50F06) | pointed cone-ogive cylinder, f.r. 7.33 + 6 triangular wings AR 0.67-4, double wedge 8 % | 1.50, 2.02 | CL, Cm, interference factors (body, wing, combination) | WT (Ames 1x3 ft) | 19930084523 (opened, 52 p.) | PLOT (Table 1 geometry only); vs Allen-Perkins/Spreiter theory |
| **N6** NACA RM A51C08 (Spahr & Robinson) | canard missile (Grumman XSSM-N-6), cruciform trapezoidal wing, body alone and components | 1.5, 2.0 | dCL/dalpha, dCm/dalpha, N.P. in **Table II** | WT | 19930086621 (opened) | TAB summary (e.g. body alone dCL/dalpha 0.035 per deg at Mach 1.5, 0.042 at 2.0; theory in brackets). canard/ramjet, not a rocket |
| **N7** NACA RM A50C20 (Spahr & Robinson) | ramjet test vehicle, 4 wing configs | 2.0, 2.9 | Table II summary | WT | 19930086275 (opened) | TAB summary; ramjet, low relevance |
| **N8** NASA TM X-1684 (Jernell 1968) | 0.25-scale Tomahawk launch vehicle, body f.r. and fin planform and cant variations | 2.30-4.63 | CN, Cm, CA | WT (UPWT) | 19690001401 (opened) | PLOT |
| **N9** NASA TM X-1771 (Jernell 1969) | 0.41-scale Cajun with antennas | 2.30-4.63 | CN, Cm, CA, roll | WT | 19690011744 (opened) | PLOT |
| **N10** NASA TN D-5378 (Fournier, Hinson, Langhans 1969) | 1/7-scale two-/three-stage rocket, trapezoidal cruciform fins | 0.4-4.63 (two-stage); 0.4-1.0 (three-stage) | CN, Cm, CA | WT | 19690025608 (opened) | PLOT |
| **N11** NASA TN D-1958 (Kelly & Keynton 1963) | 1/15-scale Blue Scout (finned, with/without base flares) | 0.60-1.03 | CNalpha, x_cp | WT (8-ft TPT) | 19630012011 (opened) | PLOT |
| **N12** NACA RM SL56A30 (Fischetti 1956) | fin-stabilized external store, f.r. 7.7, 4 trapezoid fins | 0.60-1.03, 1.2 | CL, Cm | WT | 20050028473 (opened) | PLOT (Table I ordinates) |
| **N13** NACA RM L53J06 (Burrows & Newman 1954) | wingless fin-controlled missile, delta fins, boattail | 0.50-0.88 | static stability, fin normal force | WT (Freon-12?) | 19930093747 (opened) | PLOT, Table I results |
| **N14** NASA TN D-3182 (Yuska 1966) | 1/5-scale rocket second stage, 4 thick wedge fins | 1.79-3.47 | CNalpha, x_cp/d, CA | WT | 19660004864 | PLOT; used by Bowshock |
| **N15** NACA TN 3300 (Bromm 1954), AGARD-B | 60 deg delta wing + body (8.5 d), wing 4 d span; **not a rocket tail** | 1.62, 1.94, 2.41 | CL, CD, Cm | WT (Langley 9-in) | 19930084038 (opened) | PLOT. Hills AGARDograph 64 (1961) review of AGARD-B/C calibration data from many tunnels: https://publications.sto.nato.int/publications/AGARD/AGARD-AG-64/AGARD-AG-64.pdf [UNVERIFIED: HEAD/GET timed out here]; AGARD-AR-303 vol. 1 (CFD test cases) https://publications.sto.nato.int/publications/AGARD/AGARD-AR-303-VOL-1/AGARD-AR-303-Vol-1.pdf [UNVERIFIED, found by search]. |
| **N16** NASA TM-100063 (Nielsen 1988), "Present status and future of missile aerodynamics" | **describes the Triservice / NASA database**: body = 3.0-cal ogive + cylinder, 12.5 cal total; cruciform tail fins AR 0.25-4.0; "Mach range 0.6 to 4.5, alpha to 45 deg, arbitrary roll" | 0.6-4.5 | fin and body loads | WT | 19880020389 (opened, 37 p.) | description only; this is the data behind Missile DATCOM and M3HAX. |
| **N17** Allen, Shaw, Sawyer, J. Spacecraft & Rockets 27(1) 1990 "Analysis of selected data from the Triservice missile data base" (AIAA 89-0478) | Triservice body + fins | 0.6-4.5 | | WT | 19900036199 / 19890038020 [search] | the primary Triservice data volume, NASA/TM-2002-211653 (Allen, "The Triservice Missile Database") is cited by TM-2005-213541 but **I could not find it on NTRS or archive.org -> [UNVERIFIED]** |
| **N18** NASA TM-84599 (Spearman 1983), "The role of wind tunnels in predicting sounding rocket aerodynamics" | review of Arcas, Tomahawk, Argo D-4, Cajun, hammerhead, 4-stage rockets | 0.4-4.63 | qualitative: Arcas CP moves forward ~20 % of body length across the Mach range; pitch-up near alpha 8-12 deg | review | 19830009240 (opened) | its reference list is a roadmap: TN D-2190 (McKinney, Argo D-4), TM X-1152 (Hayes & Corlett), TM X-1498 (Blair & Camel), TM X-124 (Gregory & Carraway), TN D-2576 (Falanga, spinning Cajun), TN D-839 (Spearman) |

### 1D. Real flight / hobby-scale data and low-speed

| ID | What | Mach | Quantity | Type | Access | Notes |
|---|---|---|---|---|---|---|
| **H1** Barrowman thesis, NASA/TM-2001-209983 (1967) section 5 | validation of Barrowman's own method | Aerobee 350 WT to supersonic | CNalpha, x_cp | WT data from McNerney, Space General Corp. 1963 (not public) | https://ntrs.nasa.gov/citations/20010047838 (opened, 103 p.) | Max deviation of theory: **CNalpha 7.83 %, CP 1.18 %**; WT accuracy "about 6 %" (PDF p. 76). Roll forcing (Tomahawk, unpublished data): 7.54 % mean; Clp vs Basic Finner (Nicolaides BuWeps TN-100A): 5.68 %; drag Aerobee 150A: 8.52 %; **pitch damping: "no C_mq experimental data available ... no comparison attempted"** (section 5.50, PDF p. 76) |
| **H2** Barrowman NARAM-8 R&D report (1966), Centuri TIR-30 / TIR-33 | CP of model rockets | subsonic | CP by flight/balance | RF (amateur) | https://www.nakka-rocketry.net/articles/Barrowman.NARAM-8.pdf (opened, 116 p.; OCR noisy) | "Verify analysis by experiment" is a stated step (PDF p. 5). The "16.5 in measured vs 16.7 in calculated" flight CP check is reported by a secondary source [2nd]; I could not locate the page in the OCR. |
| **H3** Estes TR-5 "Building a Wind Tunnel" (1963); TR-11 Gregorek "Aerodynamic Drag of Model Rockets" (1970) | model rocket wind tunnels; drag | < 0.3 | drag (TR-11), method (TR-5) | WT / RF | TR-5 https://www.modelrockets.nl/downloads/educatie/download/TR-5%20Building%20a%20Windtunnel.pdf (HTTP 200); TR-11 https://openrocket.info/assets/estes_drag.pdf (HTTP 200) | drag only; no CNalpha/CP tables that I found [2nd] |
| **H4** DeMar, NAR R&D NARAM-37 (1995) | 16 models, drag at 33 m/s | 0.1 | CD only | WT | https://www.rocketmime.com/rockets/ModelRocketDragAnalysis.pdf (HTTP 200) | reference area inconsistent with own models [2nd]; no stability data |
| **H5** Cranfield College of Aeronautics TN 29 (Harris & Appleby 1955) | 60 mm rocket, 4 flat-plate fins, 3 spans + none | 0.12 | C_L, C_D, C_m vs alpha (Table I) | WT | https://dspace.lib.cranfield.ac.uk/handle/1826/11132 (HTTP 403 to me) -> existence [2nd]; lift slopes 8.37, 6.60, 4.87, 2.01 /rad; theory CP 0.34-0.70 cal forward of measured [2nd] | the only hobby-scale subsonic TABULATED CNalpha+CP set I know of; **[UNVERIFIED by me]** |
| **H6** NAL TR-814 (Shirouzu et al. 1984) | 1/10 TT-500A, cone nose, 4 trapezoidal tail fins | 0.50-0.95 | C_N, CP | WT | https://jaxa.repo.nii.ac.jp/records/45072 (HTTP 200) | plot only [2nd] |
| **H7** NASA TN D-1786 (Brown & Putnam 1963) Trailblazer II | 3 fin sets | 0.2 | CN, Cm, fin AC | WT | NTRS 19630005431 [2nd] | plots; shows CP change with fin area |
| **H8** Bryson et al., Aerospace 3(2):10 (2016), UC Rocketry vertical wind tunnel | sounding rocket with canards/fins | low | **roll dynamics** vs flight | WT + RF | https://doi.org/10.3390/aerospace3020010 (abstract opened via Crossref) | roll angle errors 0.26-1.5 deg; no CNalpha/CP |
| **H9** Box, Bishop, Hunt, Cambridge Univ. 2009, "Estimating the dynamic and aerodynamic parameters of passively controlled high power rockets for flight simulation" | HPR | | method collation (CP, damping, normal force) + flight comparison | RF | https://cambridgerocket.sourceforge.net/AerodynamicCoefficients.pdf (opened, 18 p.) | method paper, no CP measurements |
| **H10** Apogee comparisons: RASAero II (https://www.rasaero.com/comparisons-alt.htm, opened) | 30+ HPR flights | to Mach 4+ | **apogee only**, mean 3.47 % ([search] statement) | RF vs MODEL | | validates drag + mass + thrust, **not CP or CNalpha**; RocketPy docs examples likewise (apogee/time/velocity). No published measured-vs-predicted **CP** for any amateur rocket exists in what I found. |

---------------------------------------------------------------------------------------------------------------------------------------------
## 2. Depth on the most useful tabulated sets

### 2.1 D1 DREV-TM-9703 Table IX (Basic Finner, free flight, Mach 1.08-4.30), my reading of the archive.org full text

Citation: Dupuis, A. D. and Hathaway, W., "Aeroballistic Range Tests of the Basic Finner Reference Projectile at Supersonic Velocities",
DREV-TM-9703, Defence Research Establishment Valcartier, August 1997, DTIC ADA636861.
URL opened: https://archive.org/details/DTIC_ADA636861 (full text https://archive.org/stream/DTIC_ADA636861/DTIC_ADA636861_djvu.txt).
Geometry: 30 mm models, 1 cal = 30.0 mm (Fig. 2), 20 deg cone, 4 fins 1 cal chord/span, 0.08 cal thick at the TE, canted ~2 deg (Table III), moment centre 5.5 cal from the nose;
Re on length 7e6-30e6 (Mach 1.0-4.5). Table IX = "Six-degree-of-freedom aerodynamic coefficients, multiple fits" (one row per Mach group, all shots pooled).
The OCR column order was checked for consistency: CP = 5.5 - Cma/CNa gives 8.35 -> 6.51 cal, falling smoothly with Mach, and agrees with the NOL tunnel CP
7.2-8.2 cal at Mach 1.58-2.48 in the secondary write-up.

| Mach | CX0 | CNalpha (/rad) | Cmalpha (/rad, about 5.5 d) | x_cp (cal from nose, (mine)) | Cmq (/rad, as printed) | Clp (as printed) |
|---:|---:|---:|---:|---:|---:|---:|
| 1.077 | 0.863 | 18.47 | -52.648 | 8.35 | -322.4 | -18.16 |
| 1.293 | 0.731 | 18.27 | -50.968 | 8.29 | -487.4 | -23.57 |
| 1.832 | 0.585 | 11.78 | -27.976 | 7.87 | -377.7 | -22.35 |
| 2.375 | 0.484 | 10.52 | -18.904 | 7.30 | -306.5 | -18.31 |
| 2.718 | 0.435 | 9.01 | -15.199 | 7.19 | -335.5 | -16.65 |
| 3.147 | 0.373 | 8.69 | -12.456 | 6.93 | -260.1 | -13.50 |
| 3.734 | 0.309 | 8.32 | -9.533 | 6.65 | -239.8 | -13.18 |
| 4.300 | 0.271 | 7.74 | -7.853 | 6.51 | -247.0 | -11.71 |

Probable errors printed in parentheses under the entries (OCR): CNalpha 1-4 % at Mach 1.83-4.30, 2-3 % at 1.077/1.293; C_malpha 3-6 %; C_mq 3-7 % (33 % at Mach 3.73 for one fit);
C_lp 0 % (printed). The Cmq column is the pitch-damping sum Cmq + Cmalpha_dot in the usual range-reduction sense; the report does not state the rate non-dimensionalisation in
the pages I read -> its convention (q d/2V presumed) must be confirmed before any test is written. Per [2nd], DREV's C_lp agrees with AEDC's convention per p d/(2V).
No round flew between Mach 1.377 and 1.799 ([2nd]). Single-shot values (Table VIII) are noisier, e.g. CNalpha 18.73, Cma -50.489, Cmq -332.0, Clp -18.2 at Mach 1.056.
Use: C_Nalpha/x_cp column is an immediate supersonic test of Bowshock's fin lift (square fins, AR(exposed)=1, root 1 cal, body radius 0.5 cal => s/r = 1, so strongly interference-dominated);
Cmq and Clp columns are the **only tabulated damping reference to Mach 4.3** in my inventory.

### 2.2 D2 Allen NASA/TM-2005-213541 supplement: CNalpha and CP I computed from the ASCII tables

URL: https://ntrs.nasa.gov/citations/20050165156 (zip, 38 MB). File `20050165156/TM213541_data_files/data-files/ASCII-tabulated`: 1059 blocks headed
`STRAKE-TAIL MISSILE  TEST nnnn RUN n CONFIGURATION c MACH m PHI phi RNFT 1.5 FINSET f`, then rows `ALPHA DEL1..4 CNF CAF CPM CRM CYM CSF CNF1..4 ...`.
Report geometry (PDF pp. 6-9, 11): body D 3.15 in, L 42.528 in (L/D 13.5), nose 6.293 in to 2.694 in then cylinder, cone frustum, 1.371 in boattail ~2.3 deg (Fig. 6);
tail fins root 1.992, tip 1.213, exposed span 1.953, thickness 0.110 in, swept LE; Aref 0.0541 ft^2; the configuration moment centre is 23.387 in aft of the nose (55 % of L).
Configs: 3 = small nose + tails, no strakes; 6 = small nose alone; 1,2 = + long/short strakes; 4,5 = strakes without tails; 7 = large nose. Finset 1 = all fin deflections 0.

My fit (least squares of CNF and CPM versus alpha, -2.5 to +4.5 deg; CNalpha per rad on Aref; x_cp = 23.387 - 3.15*Cmalpha/CNalpha inches from the nose; PHI = roll angle):

| Mach | Config 3 (body + 4 tails), PHI 0: CNalpha | x_cp (cal from nose) | PHI 45: CNalpha | x_cp | Config 6 (body alone), PHI 0: CNalpha | x_cp (cal) |
|---:|---:|---:|---:|---:|---:|---:|
| 0.60 | 6.59 | 9.89 | 6.13 | 9.67 | 2.23 | 3.40 |
| 0.90 | 7.19 | 10.13 | 6.59 | 9.86 | 2.31 | 3.44 |
| 1.18-1.19 | 8.59 | 10.56 | 8.23 | 10.45 | 2.55 | 3.66 |
| 1.70 | 6.22 | 9.12 | 6.11 | 9.01 | 2.96 | 3.91 |
| 2.36 | 5.27 | 7.69 | 5.08 | 7.58 | 3.26 | 3.80 |
| 2.86 | 4.87 | 7.24 | 4.88 | 7.09 | 3.18 | 3.86 |
| 3.95 | 4.49 | 6.43 | 4.23 | 6.33 | 3.50 | 4.22 |
| 4.63 | not fitted (run exists; alpha-grid differs) | | | | | |

These agree with the independent secondary fits (6.59 / 7.19 / 8.59 at Mach 0.60 / 0.90 / 1.19, CP 9.89 / 10.13 / 10.56 cal) to the last digit, which validates my parser.
Interpretation for a rocket: a 4-fin tail on a long slender body: the supersonic CNalpha falls from 6.2 (Mach 1.7) to 4.5 (Mach 3.95) while the CP moves **2.7 cal forward**
(9.12 -> 6.43), i.e. the same trend as the Arcas D-4014 (~20 % of body length). The body-alone CNalpha grows with Mach (2.2 -> 3.5), confirming that a Mach-independent
Barrowman body term (2 per rad) is low at M > 1.5 and the carry-over onto the tube is important (Bowshock's Syvertson-Dennis carry-over addresses this).
Roll sensitivity: PHI 45 is 0-8 % lower in CNalpha than PHI 0 and 0.1-0.3 cal further forward. Tail geometry is a clipped, swept trapezoid with small exposed span ratio (span/D 0.62): a decent proxy for a rail-button-free 4-fin HPR tail.
Re = 1.5e6 per ft (tunnel, fixed transition not stated for this report), i.e. ~ 4.1e6 on body length (mine).

### 2.3 D3 Allen NASA/TM-2001-210652 (12 fins on a 3-cal tangent ogive body)

Table 1 (PDF p. 18, opened; fin number: root / tip chord in, semispan in, AR, taper, planform area in^2, t/c): fin 1: 3.0/0.0, 1.5, 2.00, 0.0, 2.250, 0.061;
fin 2: 3.0/0.0, 3.0, 4.00, 0, 4.500, 0.067; fin 3: 3.0/0.0, 4.5, 6.00, 0, 6.750, 0.067; fin 4: 3.0/1.5, 1.5, 1.33, 0.5, 3.375, 0.061; fin 5: 3.0/1.5, 3.0, 2.67, 0.5, 6.750, 0.067;
fin 6: 3.0/1.5, 4.5, 4.00, 0.5, 10.125, 0.071; fins 7-9: 6.0/0.0 with semispans 1.5/3.0/4.5 (AR 1.00/2.00/3.00, areas 4.5/9.0/13.5, t/c 0.031-0.036);
fins 10-12: 6.0/3.0 with semispans 1.5/3.0/4.5 (AR 0.67/1.33/2.00, areas 6.75/13.5/20.25). Reference: Aref = 0.0491 ft^2 (D 3.0 in); moment centre 21.0 in (58.3 % of L) aft of the nose; roll 0 (fin pair horizontal).
Tables 4(a)-4(jj) (fin-body), 4(kk) (body alone), run headers carry TEST, RUN, Mach, Re/ft (2.0-2.7e6); columns alpha, CN, CA, Cm, CNF, CHM, CRBM.
Mach list (counted from run headers): 0.60, 0.90, 1.20, 1.60, 2.00, 2.30, 2.96, 3.95. This is the best **systematic fin-geometry sweep through Mach 4**
(AR 0.67-6 and taper 0/0.5 at fixed body) and includes fin-alone-on-plate loads, which gives the fin-body carry-over factors directly (that is what Missile DATCOM's carryover
was rebuilt from, TM text p. 1). Caveat: only a horizontal pair is on the body, so a 4-fin rocket needs a cruciform (two-pair) correction that this data set does not provide.
Secondary fits [2nd] (CNalpha/rad at Mach 0.60/0.90/1.20): fin 12 pair 25.8/28.6/33.2, CP 7.95/7.96/8.29 cal; fin 8 pair 12.9/13.8/14.3, CP 7.70/7.79/7.87; body alone 2.46/2.59/2.72, CP 2.88/3.05/2.92.

### 2.4 D4 AEDC-TR-75-125 (Martin Generalized Research Model) beyond Test 1

Opened vol. 1 (https://archive.org/details/DTIC_ADB010053): abstract "five body configurations, three wing configurations at various body locations, and 15 tail fin configurations ... tabulated and plotted
for Mach 0.20 to 4.63, alpha -20 to 20 deg"; fin loads by reflection-plane technique, Mach 0.80-2.16, alpha 0-210 deg. Section 3.4 (Test 3, Langley UPWT, Re 3.0e6/ft, **Mach 2.36-4.63**,
alpha -4 to 24 deg, roll 0 and 45 deg, tail-fin deflections 0/20 deg, **3 tail fin configurations and 1 wing configuration**, main-balance data in Appendix C); section 3.5 (Test 4, UPWT,
Mach 2.36-4.63, alpha -5 to 22, roll 0 and -90 deg, **6 tail fin configurations**, Appendix D). Transition fixed with No. 60 sand (1/16 in strip). Plotted comparisons: Figs. 24-27 (Test 3), 28-29 (Test 4).
Fin F13 is the one Bowshock already uses (Table 1: b 2.8111, CR 3.7478, CT 1.8815, X 2.0527 in, body B4 = tangent ogive 2.5 d, cylinder to 9.5 d).
Vol. 2 (https://archive.org/details/DTIC_ADB010054) holds the numeric tables; parse it from page images as `grm.rs` did. This gives a **supersonic extension of the existing GRM fixture at zero new geometry cost**.

### 2.5 Pitch-damping measurements (Cmq + Cmalpha_dot), where numbers exist

- DREV Table IX (above): Basic Finner, FF, Mach 1.08-4.30, column Cmq.
- NAVORD 4516 (NOL tunnel, free oscillation): Basic Finner, Mach 1.58-3.24, damping force and moment (plots Figs. 16-22; the report compares them with NOL and BRL ranges).
- Franzmann, "Low-Interference Wind Tunnel Measurement Technique for Pitch Damping Coefficients at Transonic and Low Supersonic Mach Numbers", Aerospace 9(2):51 (2022),
  https://www.mdpi.com/2226-4310/9/2/51 (opened, full text via reader): ISL trisonic tunnel, eight 0.5 mm steel-wire suspension, high-speed-camera log decrement, **Basic Finner 263 wind-on tests and ANSR 293 tests, Mach 0.6-2.0**,
  D = 20 mm (blockage 0.26 %); "In comparison to free-flight tests the accuracy is significantly improved and result uncertainties are reduced by an order of magnitude"; results shown in Figs. 10-11, 14 (PLOT only), compared with CFD (transient planar pitching, modified lunar coning) and
  free-flight literature. In the subsonic range the damping magnitude grows toward Mach 1 (conclusions); CFD planar pitching ~10 % lower than lunar coning for ANSR (Franzmann section 6.2).
- Bhagwandin & Sahu, "Numerical Prediction of Pitch Damping Stability Derivatives for Finned Projectiles", ARL-TR-6725 (Nov 2013), https://archive.org/details/DTIC_ADA592550 (opened): RANS pitch damping force and moment for the Army-Navy Finner (ANF) and Air Force Finner (AFF)
  vs free-flight and wind-tunnel data, **Mach 0.5-4.5**; appendix Tables A-1, A-2 (CFD values, MODEL OUTPUT); Fig. 5 replots the DRDC TM 2002-136 CNalpha; Magnus neglected usually over-predicts pitch damping magnitude (abstract/conclusion text).
- Henning NASA Memo 12-2-58L (N1) and Lundstrom RM L57A31a (N2): free-flight (pulse rocket) Cmq of 6-fin and 4-fin cruciform bodies at Mach 1.4-3.2 and 1.7-2.4 (PLOT).
- Barrowman (H1) found no usable Cmq data in 1967; the modern situation is the DREV and NOL Basic Finner points and Franzmann's WT points, i.e. one configuration.
- Cmq of a slender body without tails is not covered by any of these; hobby-relevant "strip-theory" damping for tail-less segments has no direct measurement in the inventory.

### 2.6 Roll damping (Clp) measured sets

Basic Finner only: DREV Table IX column (above), NAVORD 6652 Table 2 (Mach 1.53-4.81), BRL 711 (Mach 1.59-2.68, FF), AEDC-TR-76-58 (Mach 2.5, plus Mach 0.22), ARL-TR-846 (review).
Per the secondary write-up [2nd] these four independent sets agree within ~11 % of DREV's, and Nicolaides' points that Barrowman used for his Fig. 5-7 (BuWeps TN-100A, Missile Flight and Astrodynamics, 1959) lie **above** DREV's in magnitude (1.12-1.20 x BRL, 1.28-1.38 x NOL),
so a roll-damping model calibrated to Barrowman's Fig. 5-7 is biased high against the DREV/NOL/BRL consensus; that source was not reached by me. NACA RM SL54A13 (N3) adds a non-BF free-flight sample (Mach 0.6-1.56).
Subsonic Clp scatters with spin rate in all tunnel sets (NOL Mach 0.77: -9 to -17 in its convention per [2nd]).

---------------------------------------------------------------------------------------------------------------------------------------------
## 3. Recent (2005-2026) validation papers and code-vs-data comparisons

| Item | What it validates | Verified? | Numbers quoted |
|---|---|---|---|
| ARL-TR-6725 (2013) Bhagwandin & Sahu | CFD pitch damping vs WT/FF for ANF and AFF, Mach 0.5-4.5 | opened | planar-pitching grid differences <= 2.3 % (Mach 1.1) between fine and medium grids (Table 1) |
| Franzmann, Aerospace 2022 | WT damping measurement vs CFD and FF | opened | see 2.5 |
| Missile DATCOM validation, AIAA 2005-5086 "High Angle of Attack Aerodynamic Predictions Using Missile Datcom" | Missile DATCOM vs Triservice-type tests | **[search] only** (Scribd copy: https://www.scribd.com/document/685991342/6-2005-5086) | search synopsis: normal force "within 15 %", CP "within a quarter caliber at alpha > 5 deg" for cone/tangent-ogive bodies, < 20 % below alpha 25 deg. Not read: [UNVERIFIED] |
| Nielsen NASA TM-100063 (1988) | status of tri-service database and prediction methods | opened | (database description only) |
| Moore et al. AP93: "Improved Aeroprediction Code. Part 1. Summary of New Methods and Comparison with Experiment" (NSWC, 1993) | planar aerodynamics of axisymmetric rocket-type weapons over the full Mach range, alpha <= 30 | abstract opened, ia DTIC_ADA266015 | |
| NPS thesis ADA225403 (1990?) "comparison of NSWC aeroprediction and MISSILE DATCOM vs experiment (TMX-1751 CP comparison)" | | [search] only (https://apps.dtic.mil/sti/tr/pdf/ADA225403.pdf) | [UNVERIFIED] |
| ARL-TR-9287 (2021) "Comparison of Aeroprediction Methods for ..." https://apps.dtic.mil/sti/pdfs/AD1147976.pdf | aeroprediction methods vs data | [search] title; **PDF not obtainable** (HTML stub, archive.org 404) | [UNVERIFIED] |
| AGARD-AR-138 (1979) "Experimental data base for computer program assessment" | WG recommended test cases incl. wing-body | [search] (http://servidor.demec.ufpr.br/CFD/bibliografia/aerodinamica/AGARD_1979.pdf) | [UNVERIFIED] |
| Barrowman 1967 (H1) | the Barrowman method itself vs WT | opened | CNalpha 7.83 %, CP 1.18 % |
| RASAero II apogee comparisons; RocketPy flight examples | apogee prediction | opened (rasaero.com) | RASAero mean apogee error 3.47 % ([search]); table rows e.g. +10.14 % ("Don't Debate This"), +8.94 %; **no CP validation** |

Search for "Barrowman accuracy" and "high power rocket CP wind tunnel CFD" returned only forum posts and student papers (e.g. UiTM IJIE 16(8):300-310, 2024, https://journal.uthm.edu.my/index.php/ijie/article/download/18215/7128/91234:
Barrowman equations only, no measurement). I found **no peer-reviewed measured-CP vs Barrowman/OpenRocket/RASAero comparison for a finned HPR rocket**.

---------------------------------------------------------------------------------------------------------------------------------------------
## 4. Not found / limits

- DRDC TM 2002-136 and 2002-008 PDFs (the dense Mach 0.5-4.1 Basic Finner CNalpha/CP tables), AFATL-TR-81-87 (West), NASA/TM-2002-211653 (Triservice database), AGARDograph 64 PDF, ARL-TR-9287: not opened by me.
- "Sandia/Redstone standard missile" and Ames 1x3 cruciform series: no tabulated finned-rocket CNalpha/CP set found beyond N5-N7 (plotted).
- No tabulated Cmq for a **tail-less or hobby-type** body; no measured Clp below Mach 1.5 without spin-rate scatter.
- Allen 2001: I did not extract numerical CNalpha/CP (digits garbled by OCR); the table in 2.3 for Mach 0.6-1.2 is secondary.
- Hobby WT sets (Cranfield N29, NAL TR-814, TN D-1786) not independently opened (403 / plot-only).

---------------------------------------------------------------------------------------------------------------------------------------------
## 5. Recommendation (ONE)

**Adopt three measured fixtures that fill the specific gaps in Bowshock's validation, in this order: (1) DREV-TM-9703 Table IX (all of the Cna, Cma, Cmq, Clp columns, Mach 1.08-4.30, BF); (2) NASA TM-2005-213541 supplement configs 3 and 6 (tail-only and body-alone, Mach 0.6-3.95, tabulated); (3) AEDC-TR-75-125 Tests 3-4 (Mach 2.36-4.63, GRM body B4 with 3-6 tail fins).**

What Bowshock does today (from the repo): CNalpha/CP is checked against the Arcas (plots), Yuska (plots), a digitised ANF replot, and GRM Test 1 (Mach 0.8-1.3); `Aero::damping_sum` (strip theory sum CNalpha_i (x_i - cg)^2 plus Jorgensen crossflow body damping, `aero/mod.rs`, `flight/dynamics.rs`) and `RollAero` (fin strip theory -sum N K CNalpha_1 A_ref arm^2) have **no measured test at all**.

Expected change:
1. **Damping becomes testable.** The DREV Basic Finner Cmq (-240 to -490 /rad) and Clp (-11.7 to -23.6) columns and the NOL/BRL Clp points provide the first reference. Expected outcome (INFERENCE, to be measured, not yet run): Bowshock's pure-strip Cmq will under-predict by the body/nose carry-over and the sum Cmq + Cmalpha_dot (strip theory contains no Cmalpha_dot-like lag), and Clp will land within the 10-25 % scatter band of the four independent Clp sets; Barrowman-calibrated roll damping would read high against them (see 2.6).
2. **Supersonic CP is checked beyond the Arcas.** TM-2005-213541 config 3 gives a CP that moves 9.1 -> 6.4 cal (Mach 1.7 -> 3.95) on a 4-fin tail and CNalpha 6.2 -> 4.5 /rad; DREV gives 8.35 -> 6.51 cal and CNalpha 18.5 -> 7.7 /rad for a low-AR square-fin finner. Bowshock's tuned `w = 1/(1+(x/3.2)^2)` fin-body fade and Busemann alpha growth are exactly what these tables test; the Arcas CP trend (forward 20 % of length, Spearman TM-84599) is the only supersonic CP check at present.
3. **Transonic and body-alone rows (Mach 0.6-1.2) from TM-2005-213541 config 6** (CNalpha 2.23 -> 2.55 /rad, CP 3.4-3.7 cal) test the Barrowman Mach-independent body term and the nose carry-over: a +4 % rise of body-alone CNalpha from Mach 0.6 to 0.9, +14 % by Mach 1.18, +43 % by Mach 2.86 and +57 % by Mach 3.95 is measured, while Bowshock's body term is Mach-independent below the Syvertson-Dennis regime.

Acceptance bands to use, taken from the data themselves (not from any program): wind tunnel CNalpha is +-3-6 % (D-4014 +-0.03 in CN; Barrowman's own WT accuracy "about 6 %"), so require Bowshock within 10 % of CNalpha and 0.3 cal of x_cp for the tabulated finned sets; for damping use the printed probable errors (3-7 % Cmq, ~0 % Clp, 11 % set-to-set Clp) plus the tool's own convention uncertainty (confirm C_mq denominator in DREV before coding).

---------------------------------------------------------------------------------------------------------------------------------

# Part 6: Non-linear angle-of-attack behaviour to 20 degrees: synthesis across the parts

| Piece | What is measured / published | Where in this file | Effect on Bowshock's total CN and CP at alpha 10-20 degrees |
|---|---|---|---|
| Body viscous crossflow | Allen-Perkins / Jorgensen total force is right (TN 3716, Mach 1.98: CN within about +-10 % at 10-20 degrees); the effective crossflow drag ramps up behind the nose, so the load centroid is aft of the planform centroid (0.3 d at L/d 20) | Part 1 sect. 2, 2.1, 8B | CP aft by about 0.2 cal at 20 degrees on a 20-cal body; CN unchanged |
| Body potential lift | `sin(alpha)/alpha` factor (Jorgensen's `sin 2alpha cos(alpha/2)`), carry-over, Mach dependence of nose slope | Part 1 sect. 1, 3, 5 | see recommendation 1 |
| Fin alone: Busemann cubic | exact 2-D flat plate agrees with the cubic to 3 % up to 15 degrees for Mach 1.5-3, cubic over-predicts by +3..+12 % at 15-20 degrees for Mach >= 4; **measured AR >= 2 wings grow 0 to -7 %** between 10 and 20 degrees at Mach 2.16 (NASA TP-1889), AR <= 1 wings +9 to +11 % | Part 2 sect. 4.1-4.4 | Bowshock factor 1.099 / 1.192 / 1.357 / 1.575 at 20 degrees for Mach 2/3/4/5 is too high for AR >= 2 fins |
| Fin stall | 20-degree cap (Barrowman/Niskanen); flat-plate fin alone peaks at alpha about 55 degrees supersonically, breaks at 25-30 degrees subsonically (Allen 2001 Fig. 14) | Part 2 sect. 4.3; Part 3 sect. E | cap is acceptable subsonically, conservative supersonically |
| Interference | Tri-service/NASA data: `K_W(B)` -> 1 and `K_B(W)` -> small by alpha about 20 degrees (Mach 2.5-4.5); cross-flow Mach number `M sin(alpha)` correlates `K_W` | Part 3 sect. E | lowers fin-related CN by an estimated 10-30 % at 20 degrees; Bowshock keeps `K` constant |
| CP vs alpha (measured) | CP moves forward with alpha (Rep. 1307 Figs. 36-37; Arcas pitch-up near alpha 8-12 degrees, Spearman TM-84599); the body viscous load moves it aft | Part 3, Part 5 | the two effects partly cancel in Bowshock today; correcting only one of them would bias the CP |

**Combined recommendation (alpha).** (i) Implement the AR-aware fin non-linearity and the cross-flow-Mach decay of the interference **together**, because each removes lift that the other partly hides; (ii) move the body viscous load aft with the Perkins-Jorgensen ramp; (iii) validate the total with the tabulated alpha sweeps of NASA TM-2005-213541 (alpha -2 to 22 degrees, roll 0-90 degrees, Mach 0.6-3.95) and TM-2001-210652 (to 30 degrees on the body, fin balances on body and flat plate) before changing coefficients. Expected net change at alpha = 20 degrees (INFERENCE from the quoted trends): fin-related CN -10..-40 % (Mach 2-5, AR >= 2), CP forward 0.1-0.3 cal; at alpha <= 4 degrees (static margin range) none.

---------------------------------------------------------------------------------------------------------------------------------

# Part 7: Additions to the dataset inventory found by LitLift, and AGARD-B/C

(The master inventory is Part 5; these entries were opened or checked by me.)

| ID | Configuration | Mach | alpha | Quantity | Type | Access | Tabulated? | Notes |
|---|---|---|---|---|---|---|---|---|
| L1 | NASA/TM-2001-210652, J. M. Allen (2001): 12 fin planforms (AR 0.67-6, taper 0 and 0.5), one horizontal fin pair on a body D = 3.0 in with 3-cal tangent ogive, fin balances; same fins on a flat plate for "fin alone"; body alone 4(kk) | 0.60, 0.90, 1.20, 1.60, 2.00, 2.30, 2.96, 3.95 | -2..30 body, -5..95 plate | CN, CA, Cm (body balance); fin CN, hinge and root-bending moment | WT (Langley 8-ft TPT and UPWT) | https://ntrs.nasa.gov/citations/20010020654 (opened, 305 p.) | **Yes** (Tables 4 and 5, printed pp. 12-255); **OCR text layer garbles decimals** (a re-OCR of the page images, e.g. with tesseract, is needed: in my parse up to two thirds of the numbers per table were lost) | the cleanest fin-on-body versus fin-alone data to derive `K_W(B)` and `K_W(B)+K_B(W)` directly (Missile DATCOM's carry-over was rebuilt from it); only two fins on the body, so a cruciform correction is needed |
| L2 | NASA/TM-2005-213541, J. M. Allen (2005): body D = 3.15 in, L/D 13.5, 4 in-line tail fins (root 1.992, tip 1.213, span 1.953 in, trailing edge unswept, 1.371-in boattail behind), strakes optional, 7 configurations | 0.60, 0.90, 1.18, 1.70-2.10, 2.36, 2.86, 3.95, 4.63 | -2..22, roll 0-90 | 6-component + 4 fin loads | WT | https://ntrs.nasa.gov/citations/20050160470 (opened, 115 p., geometry read by me from Figs. 6 and 9); data CD-ROM https://ntrs.nasa.gov/api/citations/20050165156/downloads/20050165156.zip | **Yes, machine readable** (LiftData's fits are in Part 5 sect. 2.2) | my comparison with Bowshock in Part 3 sect. C |
| L3 | NACA RM A55D08, D. W. Dugan (1955): moderately slender wing-body with streamwise gaps between wing and body | 1.4 | alpha and wing deflection variation | lift and moment with and without gap | WT (Ames) | https://ntrs.nasa.gov/citations/19930088635 (opened) | plotted | the only measured gap data found; large theoretical losses only at alpha near 0 and gap > 5 % semispan |
| L4 | NACA TN 3795, Nielsen, Katzen, Tang (1956; supersedes RM A50F06): cone-ogive-cylinder + 6 triangular wings AR 0.67-4, 8 % double wedge | 1.50, 2.02 | small | CL, Cm, `K_W(B)`, `K_B(W)` from component balances | WT (Ames 1x3 ft) | https://ntrs.nasa.gov/citations/19930084523 [LiftData opened] | plotted | measured division of lift between wing and body (no afterbody variant) |
| L5 | W. Pettis, RD-TM-67-5 (1967): 4 and 8 rectangular fins on a body of revolution | 1.48-2.22 | small, roll 0-45 | CNalpha vs roll and fin number | WT | [UNVERIFIED, cited by Niskanen 2009] | ? | the only data behind "no roll dependence for 8 fins, -6 % at 45 degrees for 4 fins" |
| L6 | Tri-service / NASA missile data base (Allen, Shaw, Sawyer 1989-90; Nielsen 1988; NEAR TR-360) | 0.6-4.5 | 0-45 | fin and body loads, `K_W`, `K_B` vs alpha, Mach, roll | WT | NASA TM-100063 https://ntrs.nasa.gov/citations/19880020389 (description, opened); data volume NASA TM-2002-211653 [UNVERIFIED: not found on NTRS] | in the TM text only as curves | cruciform fins, body 3-cal ogive + cylinder, fin span = one body radius |
| L7 | AGARD-B (ogive-cylinder + 60-degree delta wing of span 4 D, S_ref = 4 sqrt(3) D^2) and AGARD-C (body + 1.5 D, + T-tail) calibration models; reference review R. Hills, *A Review of Measurements on AGARD Calibration Models*, AGARDograph 64 (1961) | 0.1-8 (many tunnels) | small to 10 | CL, CD, Cm; coefficient slopes and their tunnel-to-tunnel scatter | WT, many | AGARDograph 64 PDF https://publications.sto.nato.int/publications/AGARD/AGARD-AG-64/AGARD-AG-64.pdf [UNVERIFIED: request timed out]; NACA TN 3300 (Bromm 1954, AGARD-B at Mach 1.62-2.41) https://ntrs.nasa.gov/citations/19930084038 [opened by LiftData: plotted]; geometry/ref. conventions from the search-engine summary of Wikipedia/Damljanovic et al. [2nd] | plots (AGARDograph) | **relevance is low for rocket fins**: a delta-wing/body (r/s = 0.25, wing area dominated) used to calibrate tunnels and to test wing-body codes; useful for `K_W(B)` slender-body checks at r/s = 0.25, not for four-fin carry-over |

---------------------------------------------------------------------------------------------------------------------------------

# Part 8: What matters for the landing-zone calculator, and a suggested order of work

* **Static margin is the quantity that couples aerodynamics to dispersion** (weathercocking into the wind sets the off-vertical flight angle and therefore wind drift and apogee loss). A CP error of 0.3-1.4 cal, as measured against TM-2005-213541, is 15-70 % of a typical 2-cal margin; the C_N-alpha error of 5-15 % matters less. So the **CP items** (body carry-over weight, interference and its centre, fin CP at Mach 0.5-1.05, boattail) rank above CNalpha items.
* **Damping** changes apogee by <= 0.11 % for a 50 % error in a toy planar flight (Part 4 sect. 4) and wind drift by about 1.5 %: fix it for the roll-pitch resonance flag and the weathercocking transient, not for apogee.
* **Suggested order** (my judgement, each step small and testable): (1) add the three fixtures of Part 5 sect. 5 so that every later change is scored; (2) Part 1 recommendations 1 and 3 (body carry-over weight, boattail) and Part 3 recommendation 7 (published `K_B(W)` plus its centre), judged on TM-2005-213541, Arcas and Basic Finner CP and CNalpha together; (3) the fin CP at Mach 0.5-1.05 (Part 2); (4) the pitch-damping sum rule (Part 4); (5) the alpha non-linearity pair (Part 6), last, because it needs the tabulated alpha sweeps.
* **What a new "own algorithm built on published methods" could be:** the Mach-box solver Bowshock already has can also give the supersonic planar-model carry-over onto a strip of half-width `r` behind the root (Rep. 1307 Fig. 4(b)) with any afterbody length, i.e. the finite-afterbody `K_B(W)` and its centre, which no chart in Rep. 1307 provides. This is the one place where a published theory (the planar model of Nielsen & Kaattari, RM A51J04) is extended by computation rather than by charts; validate it against Arcas (fin trailing edge 0.27 in ahead of the base, boattail), the Basic Finner (flush), and TM-2005-213541 (1.371-in boattail).

---------------------------------------------------------------------------------------------------------------------------------

# Appendix A: method and reproducibility of the digitising and hand checks (mine)

* **Pages.** NACA Rep. 1307 PDF (33 MB, 78 pages) from NTRS; Chart 1 is PDF p. 52, Charts 2-4(a) p. 53, Chart 4(b) p. 54, Chart 10 p. 65, Chart 14 p. 68, Chart 15 pp. 69-71, Chart 16 pp. 72-74 (printed page = PDF page - 4). The embedded images are 2656-2685 x 3527 px JPEGs, so 300 dpi renders (`gs -sDEVICE=pnggray -r300`) are native resolution.
* **Chart 4(b).** Gridlines located by projection peaks (rows every 0.5 of the ordinate, columns every 0.2 of `2 beta r/c_r`), masked +-3 px; 8 curves traced as the 8 dark runs in every clean column (about 850 columns); robust log-log polynomial rejection of text-box points; table by local linear fits (window +-0.05); monotone light smoothing (max change 2.7 %); circles of the table overlaid on the page and checked by eye.
* **Chart 4(a).** The scan is warped (grid lines tilt by up to 19 px), so each of the 15 horizontal and 21 vertical grid lines was fitted with its own cubic and the chart coordinates of a pixel interpolated between the fitted lines; 18 curves tracked from the clean left edge across the crowded right side by constrained nearest-run assignment; the same local fit and smoothing. Overlay checked.
* **Chart 14** (two panels with 3 and 2 nearly coincident curves) and **Chart 16** by column runs between known grid lines, read to +-0.01; Chart 1 by the closed form of Spreiter (the code's `wing_in_body`), checked against the printed curves at r/s = 0.5.
* **Scripts and tables:** `/tmp/aero-research/dig/{trace.py, warp.py, trace_grid.py, bf_check.py}`, `c4b_final.json`, `c4a_final.json` (0.2-step X grid, 18 and 8 curves), raw traces `c4b_raw.json`, `c4a_tracked.json`.
* **Hand checks (Part 3 sect. C).** `/tmp/aero-research/bfcheck/` is a scratch Cargo crate outside the repo depending on `bowshock-sim` and `bowshock-reference` by path (built with `CARGO_TARGET_DIR=/tmp/aero-research/target cargo run --release --offline`): it builds the Basic Finner, Arcas (short) and TM-2005-213541 vehicles (geometry copied from `validation_arcas_anf.rs` and read from the NASA reports), prints Bowshock's component CNalpha and CP, and the factor change was applied in Python (`bf_check.py`). Bowshock's code and tests were not modified.

# Appendix B: sources that could not be opened (consolidated)

* Not obtainable: Nielsen, *Missile Aerodynamics* (McGraw-Hill 1960; borrow-only), USAF Stability and Control DATCOM section 4 text (images), Moore's 2000 book, Vira & Fan 1982 (paywalled; abstract only), MIL-HDBK-762 (source of the 1.37 and 1.62 six/eight-fin factors), Pettis RD-TM-67-5, DRDC TM 2002-136 / 2002-008, AFATL-TR-81-87, NASA TM-2002-211653 (Triservice data base), AGARDograph 64, McCoy's *Modern Exterior Ballistics*, Mandell, Caporaso & Bengen 1973, Bryson 1953, NACA RM A50L07, the DTIC copy of Moore, McInville & Robinson ADA361829 (HTTP 403; abstract only).
* The slice agents list their own unopened items at the end of Parts 1, 2, 4, 5.
