> Literature review written during the 2026-12 aerodynamics rebuild (see `docs/aero-changelog.md`). Paths under `/tmp/` refer to scratch files (PDF text, digitisation, throw-away scripts) that were not kept; the methods adopted are cited in `docs/aero-references.md`.

# Semi-empirical rocket and missile aerodynamics: how the established codes are built and how accurate they are, and a design for Bowshock's own calibrated algorithm

Author: LitCodes (research sub-agent). Date of work: 2026-12-08. Status: research note, nothing in the repo was changed.
Scope: Part A (sections 2-3) surveys Missile DATCOM, Moore's Aeroprediction AP93/AP98/AP02/AP09, ONERA and FOI codes, RASAero II, OpenRocket, RocketPy and Barrowman. Part B (sections 4-8) designs "Bowshock's own algorithm". Part C (section 9) surveys published work on calibrating and quantifying the uncertainty of such codes. Section 10 lists what I could not verify. Section 11 is the reference list with URLs.

---------------------------------------------------------------------------------------------------------------------------------------

## 0. Summary

1. **All the established codes are the same machine.** A component build-up (body, fins, interference, friction, wave, base) in which each Mach band uses a different published theory, glued at switch-over Mach numbers, with *empirical correlations from wind-tunnel databases* filling the gaps that theory cannot (fin-body upwash, nonlinear angle-of-attack loads, base pressure, transonic). What differs is the database each was calibrated to and how much of it is public. Missile DATCOM and the AP codes publish their methods; ONERA's `MISSILE` publishes its structure and databases; RASAero II publishes **no** method (only a user manual and comparison slides; an independent thesis confirms this); OpenRocket and RocketPy are Barrowman plus a few extensions with essentially **no** fitted constants.
2. **Published accuracy statements are weaker than they look.** The headline figures are "average error" over selected configurations and Mach points, chosen and tuned by the authors: Moore's goals are ±10 % on CA and CN, ±4 % of body length on CP. The same tables show the error is concentrated in the transonic band (AP09 on the 155 mm projectile: CA error 40-42 % at Mach 0.8-0.9, CP error 9.5-13 % of body length at Mach 1.0-1.3, against CA 0.3-1.7 % at Mach 1.4-1.7). Missile DATCOM's developers' own count is 86 % of 356 comparisons "within the accuracy criterion", and the criterion is ±20 % on CN and CM. Independent wind-tunnel checks of Missile DATCOM on one projectile found CA from +28 % to -48 % depending on Mach (section 2.1). **For a model rocket whose static margin is 1-2 calibres, "±4 % of body length" is 0.8 calibre on a 20-calibre rocket: the literature's CP goal is too coarse for our use; the ±0.02 body length (0.4 cal) of NACA Rep. 1307 and the ≤0.1 cal quoted by ONERA are the relevant bars.**
3. **Nobody in the rocketry-simulator world has a data-calibrated aerodynamic model or quantified model-form uncertainty.** Box, Bishop & Hunt (2011) chose σ(CA)=0.2, σ(CN)=0.1, σ(Xcp)=0.05, σ(CD)=0.1 by judgement; RocketPy's documentation says a drag multiplier "usually has a mean value of 1 and an uncertainty of 5 % to 10 %" and the example uses 3.3 %; Bowshock's current dispersion uses one global 5 % CD σ and no CNα/CP term at all (`crates/bowshock-sim/src/analysis.rs`, `Dispersion.cd_scale`).
4. **Bowshock today** (run of `validation_arcas_anf`, 2026-12-08, working tree): against *measured* data its supersonic CA is 15-34 % low on ARCAS (NASA TN D-4014) and its CD0 is 9-24 % low on the Basic Finner, while CNα is within ±2-16 % and CP within ±0.0-0.9 cal. A consistent one-signed bias is the signature of **missing physics** (trailing-edge base of blunt fins, fin-root junction/buried friction, fin leading-edge bluntness), which must be fixed first; a calibration layer must correct only what remains (adding the Basic Finner's blunt trailing-edge base by hand moves the ANF CD0 mean error from -18 % to -1 %, mean |error| 8 %).
5. **The proposed algorithm ("Bowshock Calibrated Build-up", BCB)** = Layer 1, a build-up whose every term is the best published method, no fitted constants; Layer 2, **at most ~16 named multiplicative/additive correction factors**, each scaling one published term in one Mach band, each with a physical prior centred on "no correction" and physical bounds, fitted by a **hierarchical Bayesian linear model** (closed-form Gaussian posterior; the model is linear in the factors because the drag, normal-force and CP contributions are additive in `Aero`), with a **configuration-level random effect** (the model-form error) and a Mach-smooth Gibbs-kernel Gaussian-process discrepancy. Evaluation is **leave-one-configuration-out** (never random-point) cross-validation plus a **sealed hold-out set** used once per model version. The output is a posterior over the factors plus model-form uncertainty per quantity (CD0, CNα, CP) and Mach band, in the form the dispersion Monte Carlo needs: one correlated draw per simulated flight.
6. **Evidence the guard against overfitting is needed** (own synthetic experiment, section 6.5, script in Appendix B): with 6 band parameters and 4 training configurations, ordinary least squares reduces held-out RMSE only from 0.107 to 0.095 and its nominal 90 % interval covers 58 %; the hierarchical shrinkage model reaches RMSE 0.070 and 80 % coverage; at 16-32 configurations both converge (RMSE ≈ 0.058, coverage 0.87-0.89). The effective sample size is the number of *configurations*, not of Mach points.
7. **Data reality.** Committed measured data today: ARCAS short/long (2 configs), Basic Finner (1), Stoney's free-flight noses (≈8), Syvertson & Dennis measured ogive pressures. That identifies ~4-5 free factors, not 16. Phase 1 therefore frees only those; the rest keep their prior and contribute *uncertainty only*. Section 6.3 lists the public datasets to acquire (NACA RM A53D02, Aerobee 150A, NACA Rep. 1307 comparison configurations, Tri-Service data) and which to seal.

---------------------------------------------------------------------------------------------------------------------------------------

## 1. Conventions

**Evidence tags** used throughout: **[M]** measured (wind tunnel, free flight, real flight); **[T]** exact numerical theory (Taylor-Maccoll etc., not a measurement); **[C]** output of another code (Missile DATCOM, Cart3D, RASAero, OpenRocket, CFD): comparison point, never truth; **[V]** vendor/author claim without the underlying data; **[S]** secondary source (a search-engine summary or a paper quoting another); **[NF]** not fetched, bibliographic details from memory.

**Error definitions** differ between papers; I give them as printed. "Percent error" is (prediction - data)/data unless noted; Moore's CP error is in percent of *body length* (his eq. 42), not of the CP position.

**Rules obeyed:** only published, citable material; RASAero is described from Rogers' manual, web site and comparison slides only (nothing from `/tmp/rasaero/decomp*` or `supersonic-findings.md` is used or quoted); no constant or code of any program is reproduced.

---------------------------------------------------------------------------------------------------------------------------------------

## 2. Part A. The codes

### 2.0 The common skeleton

```
 total CN  = CN(nose + body, linear + viscous crossflow)
           + sum_fins [ K_W(B) * CN_fin,alone(M, AR, sweep, taper) ]        <- fin in presence of body ("upwash" interference)
           + K_B(W) * CN_fin,alone                                         <- body lift carried over from the fin
           + wing-tail vortex term (only with two lifting-surface stations)
 CP        = moment sum of the above (each piece has its own x_cp)
 CA / CD   = skin friction (flat plate, compressibility, roughness) + nose/boattail wave or pressure drag
           + base drag + fin friction/wave/LE/TE drag + protuberances (+ interference)
 alpha     = Allen-Perkins/Jorgensen crossflow term on the body + equivalent-angle-of-attack or Busemann terms on fins
 Mach      = separate method per band (subsonic < ~0.8, transonic ~0.8-1.2/1.4, supersonic), faired across the switch-over
```

Method switch-over points in Missile DATCOM: body at Mach 1.2 and 2.0, fins at 0.8 and 1.4 (Vukelich et al. 1988, section 2.3), "differences at method switchover kept at a minimum". Bowshock already follows this skeleton (docs/aero-references.md).

### 2.1 Missile DATCOM (US Air Force; McDonnell Douglas, now US Army AMRDEC)

**Lineage.** Vukelich & Jenkins, AIAA-84-0388 (1984) [NF beyond abstract]; Vukelich, Stoy, Burns, Castillo, Moore, *Missile DATCOM Volume I Final Report*, AFWAL-TR-86-3091 (Dec 1988); user manuals 1993, 1997 (Blake), 2008, 2011 (Rosema et al.), 2014. The 2011 manual's Tables 29, 31, 35 give the method for every term; the headings below are quoted from them.

**Component build-up** (2011 manual, Tables 29-36):

| Term | Subsonic / transonic | Supersonic |
|---|---|---|
| Body CN, potential | M < 1.2: Option 1 data charts (MBB data sheets TN-WE-2-9769 for nose-cylinder; NSWC-TR-81-156 boattail; Army AMCP 706-280 flares) or Option 2 slender-body theory | M > 1.2: second-order shock expansion (SOSE) and Van Dyke hybrid theory (NSWC-TR-81-156), modified Newtonian (NASA TN D-176) |
| Body CN, viscous | Jorgensen viscous crossflow (NASA TR R-474; AEDC-TR-75-124) | same |
| Body CA friction | Van Driest II (turbulent), Blasius (laminar), roughness per USAF DATCOM 4.1.5.1, Hoerner | same |
| Body CA pressure/wave | M < Mcrit: USAF DATCOM 4.2.3.1 | SOSE |
| Fin CN (alone) | USAF DATCOM 4.1.3.2 (subsonic), AIAA-2007-3937 with RAS data sheets (transonic), AIAA-2007-3937 (supersonic): the extracted table does not make clear which column each citation belongs to | (see left cell) |
| Fin CN viscous | USAF DATCOM 4.1.3.3 (A>0) / AFWAL-TR-84-3084 (A<0) | same |
| Fin CP | USAF DATCOM 4.1.4.2 at α = 0 (A>0, all Mach bands); AIAA-2007-3937 for the α dependence | same |
| Fin CA | Hoerner, Datcom 4.1.5.1 (friction); wave 0 below M 1.05, linear fairing 1.05-1.4 (NWL-TR-3018 potential flow above) | same; base: empirical, NWL-TR-2796 |
| Body-fin upwash K_W(B) | **empirical correlation, AIAA 96-3395** | same |
| Fin-body carry-over K_B(W) | slender-body theory, NACA TR-1307 | same |
| Vortex interference | body vortex strength/track: empirical (NWC-TP-5761); fin vortex: line-vortex theory (NACA TR-1307) | same |

**Nonlinear / interference treatment.** Body: Allen-Perkins/Jorgensen viscous crossflow added to the linear term; the code switches body CN to the "equivalent angle of attack" method for fin loads above the linear range: the fin sees an effective angle that is the sum of increments for body upwash, adjacent-fin influence, roll position, deflection and external vortices; isolated-fin nonlinear data are then interpolated at that angle (final report section 6.1). Abney & McDaniel (AIAA 2005-5086) state the Nielsen-Pitts-Kaattari method is used to 5-10° and the equivalent-angle method to about 30°.

**Calibration.** (i) the empirical correlations are fits to wind-tunnel databases (Tri-Service/NASA, MDAC and USAF data); (ii) every method was judged against the **Krieger & Williams accuracy criterion** (AIAA 81-1894, 1981; I did not read it): the tolerance on a coefficient is backed out of the performance parameter it feeds, giving "acceptable to predict CN and CM within ±20 % while CA is often required within ±10 %" (final report p. 12); (iii) **configuration incrementing** (final report, p. 116): the user substitutes measured coefficients for the first case of a run; the code computes the theory-to-experiment correction and applies it to subsequent variations of the same configuration. This is an explicit, user-level calibration layer and the closest published precedent for section 5.

**Published accuracy (the evidence, with its quality):**

| Source | What was compared | Result |
|---|---|---|
| Vukelich et al. 1988, Fig. 55 **[V,M]** | 356 comparisons on fin-alone, Harpoon, Army generalized, NASA TM X-2531, AIM-9L, LFRED, Maverick, high-α body-tail, Gomillion configurations | 86 % within the K-W criterion (per set: fin alone 91 % of 78, Harpoon 71 % of 14, Army generalized 83 % of 6, AIM-9L 100 % of 10, LFRED 69 % of 43, **Maverick 43 % of 7**, high-α body-tail 95 % of 84, Gomillion 86 % of 111). The criterion is ±20 % on CN, CM, so this is not a ±5 % statement. SOSE body alone: >65 % of configurations within 10 %, >75 % within 15 % (p. 31) |
| Nielsen, NASA TM-100063 (1988) **[M]** | Missile DATCOM on "a large number of missile configurations" with tolerance CM ±20 % or ±5 % of length, CA ±10 % (the CN line is lost in the extracted text) | within tolerance 60 % of the time for α ≤ 20°, 40 % for α ≤ 40°; "not a high-α method"; wing-body interference of closely coupled wings and tails not handled well; no model of α-δ coupling |
| Moore et al. 1993, AP93 report **[M]** | canard-controlled missile, tunnel Mach 0.2, α = 30°, δ = -20° | CP error 7.3 % of body length (Missile DATCOM) vs 2.1 % (AP93): one case |
| Abeynayake & Agon (DSTO), MODSIM 2013 **[M]** | classified conventional air-to-air missile ("System A", tunnel data) and a non-conventional streamlined missile ("System B") | mean/max relative error: **CD** System B subsonic 47 %/143 %, A transonic (M 0.95) 21 %/23 %, A supersonic (M 4.5) 17.5 %/35 %; **CL** 25 %/37 % (B), 0.5 %/0.9 % (A transonic), 7.5 %/15.8 % (A supersonic); **Cm** A transonic 3.2 %/5.1 %, A supersonic 42.5 %/52 %. Errors normalised by the α = 0-10° data, so a small denominator inflates them; two configurations only |
| Wu et al., IOP Conf. Ser. MSE 612 (2019) 032096 **[M]** | Missile DATCOM vs tunnel data on a 1:2 two-dimensional ballistic-correction (canard) projectile, Mach 0.8-3.02 | **CA** at α = 0: **+14 % at Mach 0.8, -36 % at 1.05, -48 % at 1.2, -40 % at 1.52, -40 % at 2.0, -32 % at 2.5, -29 % at 3.0** (a one-signed bias that varies by only ±10 % points with α at each Mach; over all α the range is +28 % to -48 %). **CN** at α = 6°: +54 % (M 0.8), +79 % (1.05), +60 % (1.2), +38 % (1.52), +26 % (2.0), +6.5 % (2.5), -2.8 % (3.0). **CMα**: -7 % (0.8), +81 % (0.95), -41 % (1.2), -0.4 % (2.0), -27 % (3.0) |
| Engineering Letters 27(4), EL_27_4_22 (2019) **[M]** | same projectile family, "system error compensation method" (SECM) | after compensating with the systematic error measured on a sister projectile, CA error < 3 % (< 5 % for sideslip < 4°), CN error mostly ≤ 10 %, XCP ≤ 5 % at β = 0°. Within-family calibration, no held-out *family* |
| Abney & McDaniel AIAA 2005-5086 **[M]** | six body-alone ogive/cone bodies (10-14.5 cal), Mach 0.8, α to 90° | CN error "less than fifteen percent in all cases"; the paper notes the test data give no accuracy and some axial-force data are known to be wrong |
| Teo, NPS thesis (2008) **[S,M]** | SA-2-class missile geometry rebuilt from photographs, MSIC-supplied tunnel data | CA matched "up to about Mach 2.0" power-on; mismatch with altitude traced to relative roughness; quotes "prediction of axial force within 11.69 % under certain conditions" from another study |
| Paul, Vasile, DeSpirito, ARL-TR-9287 (2021) **[M,C]** | standard ogive-body finner (1 cal = 0.03 m), spark-range free-flight data at Mach 2.0, 2.5 | CD good at Mach 2-3 (over-predicted until α > 20°); CN good to α ≈ 6° then slightly high; **no nonlinear Cm** (leeside body vortices missed supersonically) |
| Sooy & Schmidt, AIAA 2004-1246 / J. Spacecraft Rockets 42(2) (2005) **[M]** | Missile DATCOM 97 vs AP98 on body-alone, body-tail, body-wing-tail | abstract only available to me: both predict CN and Cm with minimal error for the cases shown, both give reasonable CA, AP98 more accurate on CA |

**Reading across.** DATCOM is good to ±10-20 % on CNα and CM for conventional configurations inside its database, poor on configurations with canards/closely coupled lifting surfaces, poor at α above ~20°, and its CA can be biased by tens of percent on a given configuration (the sign changes between subsonic and supersonic). Its error is **configuration-dependent and band-dependent, not random per point**: that is what motivates a configuration-level random effect (section 5.3).

### 2.2 Moore's Aeroprediction codes (US Navy NSWC Dahlgren; later Aeroprediction Inc.)

**Versions** (AP72, AP74, AP77, AP81, AP93, AP95, AP98, AP02, AP05, AP09). Documents I read in full text: AP93 (NSWCDD/TR-93/91), AP98 (NSWCDD/TR-98/1), AP02 (NSWCDD/TR-01/108), AP09 (API Report 3, Jan 2008), plus Moore, McInville & Hymer, "A Review of Some Recent New and Improved Semi-Empirical Aeroprediction Methods" (RTO-MP-5, paper 25).

**Component build-up (AP93, section 3):**
- Body alone: second-order shock-expansion theory (SOSET) with real-gas extension; improved modified Newtonian theory (IMNT); Van Dyke second-order theory combined with MNT for low-supersonic blunt noses (M 1.2 to 2-3); SOSET+IMNT to Mach ~6, real-gas/aeroheating above; transonic nose drag from a semi-empirical look-up built from Euler-code results (Chaussee), transonic boattail drag by Wu & Aoyama; **no pressure drag subsonic**.
- Skin friction: Van Driest. Base drag: **a new empirical base-pressure database (AP93) with the angle-of-attack effect from empirical figures, boattail and power-on as in AP81**; AP02 adds improved power-on base drag and base-bleed.
- Linear body lift and CP: SOSET, Tsien first-order crossflow, semi-empirical, Wu & Aoyama, or empirical depending on the Mach region; nonlinear: Allen-Perkins viscous crossflow with three AP93 changes: (1) a compressibility factor on the crossflow-drag proportionality constant (η rises from its incompressible value to 1 at crossflow Mach 1.8, from the Tri-Service data); (2) a crossflow drag coefficient Cdc that depends on whether the body boundary layer is laminar (0.4) or turbulent (1.2) below crossflow Mach 0.5 and is "slightly lower" for crossflow Mach 0.6-2.2 (Tri-Service database); (3) an empirical Mach-dependent shift of the body CP for α > 10° (zero at α = 0, linear to full at 10°). Wing-alone linear CP is **clamped** at 15 % of the chord (10 % subsonic) "which brings into the CP considerations the real viscous effects".
- Wings and tails: lifting-surface theory (subsonic), 3-D thin-wing theory (supersonic), shock-expansion strip theory at high Mach; interference by slender-body and linear theory; **line-vortex theory for wing-tail**.

**Nonlinear and interference treatment (AP93):** the interference factors K_W(B), K_B(W), k_W(B) are slender-body-theory values **plus an empirical correction as a function of α and Mach derived from the NASA Langley Tri-Service missile database**: K_W(B) = [K_W(B)]_SBT + ΔK(α/α_c, M), falling linearly beyond α_c to a floor α_q (Fig. 16 of the report). The database is for r/s = 0.5 only, and the report says so.

**Later versions:** AP98 adds roll position 45° (x-fins), distribution of the nonlinear loads along body and fins, improved axial force at α, non-axisymmetric bodies through an equivalent axisymmetric body. AP02 adds 6- and 8-fin aerodynamics, improved nonlinear aerodynamics and pitch damping, power-on base drag, base bleed, trailing-edge flaps. AP05 corrects AP02 errors. AP09 adds body-alone lift for Mach < 1.2 with boattails (afterbody lift and a boattail factor "defined by trial and error on configurations that have boattails"), nonlinear pitch and roll damping, boundary-layer displacement on fin lift.

**Calibration.** Fits to the Tri-Service/NASA database, to NSWC base-pressure databases, to Euler/Navier-Stokes output where data do not exist (AP09 Fig. 9: the factors F6, F8 "obtained from smoothed values of the ZEUS and GASP code computations and engineering judgement"), and **by hand** (the boattail factor). Validation configurations overlap the calibration ones; Moore says plainly that "validation of the AP09 code was not as complete as desired due to limited generic nonlinear roll and pitch damping data" and that much of the dynamic data have "larger than desired accuracy boundaries due to model sting and wind tunnel wall interference".

**Published accuracy.** Moore's stated goals and findings (CA, CN within ±10 %, CP within ±4 % of body length):

| Source | Configuration (measured data) | Result |
|---|---|---|
| AP98 report abstract | many configurations | "average accuracy levels ±10 percent on axial and normal force and ±4 percent of body length on centre of pressure" |
| AP02 report | tests against the Reference 70 database | AP98: CN error ≈ 7 %, CP ≈ 2 % of body length (inside the goals); AP02 reduces CN error on one set from 7.9 % to 4.2 % |
| AP09 report, 155 mm projectile (range data) **[M]**, error table per Mach | CA | AP09: **3.3 % (M 0.5), 8.1 (0.6), 16.7 (0.7), 40.0 (0.8), 42.0 (0.9), 8.7 (1.0), 1.0 (1.1), 6.4 (1.2), 5.0 (1.3), 1.7 (1.4), 0.3 (1.5-1.7)**; average 6.9 % |
| same | CNα (AP05 → AP09) | 3.5, 1.2, 1.8, 1.8, 2.8, 8.9, 13.3, 9.0, 7.4, 5.1, 2.7, 0.8, 0.8; average 4.6 → 3.4 % |
| same | CP, % of body length (AP05 → AP09) | 2.9, 4.8, 5.9, 1.5, 3.1, **9.7 (M 1.0), 13.0 (1.1), 10.1 (1.2), 9.5 (1.3)**, 8.4, 6.8, 5.3, 4.0; average 6.1 → 5.2 % |
| AP09, M33 projectile | CP | 5.4 % → 3.5 % of body length (the goal is met only after AP09) |
| AP09, 5"/54 Mk 41 | CA 7.9 %; CP 6.5 % of body length (AP09) | CP above the ±4 % goal; Moore: "spin stabilized projectiles are generally between 4 and 6 cal in length; an error of only about 0.2 cal is allowed to stay within ±4 %" |
| AP09, four boat-tailed projectiles (average) | CA / CNα / CP | AP05: 6.2 % / 7.5 % / 7.4 % → AP09: 6.2 % / 4.3 % / 4.1 % |
| AP09, five low-drag bombs | CA, CN, CP | averages inside ±10 % and ±4 % for CN and CP; CA slightly above ±10 % (only 2 configurations have CA data) |
| AP09 text on the 5"/54, citing his Ref. 63 (comparison with range tables) | range error | 1.37 % at maximum range, although the mean CA error is 7.9 %; Moore's explanation: the projectile spends little time at Mach 0.6-1.0 and the CA errors "are not always positive or negative and therefore can cancel each other out over the flight" |

**Reading across.** (i) The averages hide the transonic band. (ii) The ±4 % CP bar is easy on a long finned missile and not on a short body, and is much too loose for a rocket stability margin. (iii) The last row is the most useful single sentence for us: **trajectory-integrated error is much smaller than Mach-point error because errors cancel and the vehicle dwells in some bands more than others**: the aerodynamic uncertainty to propagate is therefore *Mach-resolved and correlated*, and an apogee/landing error budget must be computed by simulation, not read off a coefficient error.

### 2.3 ONERA `MISSILE` (France; P. Denis, RTO-MP-5 paper 26, 1998; text in French)

**Scope.** Mach 0-10, α ≤ 40°, arbitrary roll, deflections ±30°, L/D < 40, axisymmetric body with parabolic/hemispherical/conical nose, 2-8 fins per set, canards, inlets, skirts/flares, boosters.

**Build-up and nonlinear treatment.**
- Body alone: Allen-Perkins theory, C_N = C_Nα·sin 2α·(...) + η·Cdc·(S_p/S_ref)·sin²α. The **linear part (CNα and focus) is interpolated from the DFVLR body-alone databases**, extended to high fineness and Mach by ONERA tests; the **infinite-cylinder crossflow drag Cdc is extended to Mach 10 and refined below Mach 2 from ONERA tests (it depends on Reynolds number at low crossflow Mach)**; the point of application of the vortex force is fitted to tests (35-50 % of the body length affected by the vortex flow). Flared/skirted bodies by shock-expansion theory "recalé" (re-fitted) on wind-tunnel results.
- Isolated fins: **a database of wall-mounted wings measured in the S3MA tunnel**, Mach 0.4-5.5, α to 90°, AR 0.25-3, taper 0-1, various sweeps and reversed sweep; CN and CP modelled as functions of Mach, AR, taper; hypersonic interpolation above Mach 5.5. A coupling coefficient for local sideslip (measured: -8 % to +29 % change in CN at a fixed local α between roll -45° and +45°).
- Fins on body: **equivalent-angle-of-attack concept integrating vortex effects** (after Nielsen), with local α and β from body upwash, adjacent/opposite-fin interference coefficients, vortex-induced increments, local dynamic pressure, all from databases measured at S3MA and R2/R3Ch (Mach 0.4-10, α to 40°).
- Damping: slender-body theory per component (pitch, yaw), a compromise of slender-body, DATCOM and Nielsen methods for roll.

**Calibration.** Entirely database-driven: "each model in this code comes from test results or is validated by them" (summary). Applicability is stated to be exactly the region of the databases.

**Published accuracy.** Qualitative ("very good agreement") for body alone, body-skirt, wings; damping coefficients ±10 % (simple configurations) to ±30 % (complex); for a canard + eight-tail configuration at Mach 2 the CP error "does not exceed 0.1 calibre". I found no table of CNα/CP/CD errors versus Mach.

### 2.4 FOI (Sweden) and its predecessor FFA

**What is public.** (i) Status report on the Aeronautical Research Institute of Sweden (FFA) version of the missile aerodynamics program **LARV**, static properties and longitudinal damping derivatives, NASA STI 82N18308 (1981): slender-body theory for damping derivatives; "program predictions were compared to known values"; the report itself identifies the needs: *drag of excrescences, the influence of a burning motor, nonlinear effects in the stall region, centre of pressure of wings and of bodies in the presence of wings*. (ii) FOI-R--2618--SE (Robinson, 2010), a flight-mechanics model of a guided mortar: "handbook methods" (formulas from slender-body, linear-wing and Newtonian theory with empirical corrections), body CN by slender-body theory plus crossflow, lifting surfaces added in a component build-up **[S: I could not download this PDF (TLS failure) and have only search-engine snippets of its text]**.

**Verdict.** I found no public FOI/FFA document that gives the structure of a current FOI code or any validation statistic. Treat FOI as "handbook component build-up, same skeleton, no public accuracy" and do not cite it for numbers. LARV's own list of weaknesses is a fair summary of the open problems of the family.

### 2.5 RASAero II (Rogers Aeroscience; Rogers & Cooper)

**What is published.** The *Users Manual* (v1.0.2.0, 2019), a set of slides comparing predictions with ARCAS wind-tunnel data, a download page of the NACA/NASA reports used as comparison data, and web statistics. **No equations, coefficients or algorithm descriptions are published**: an independent thesis that analysed its output says "Rogers and Cooper [14] do not state the model used in RASAero II for the transonic regime, and the source code for RASAero II is proprietary" (T. J. Rose, Oregon State, 2021). Everything below is what the manual and site state.

**Component build-up (manual).** Drag at α = 0 and with α, lift and normal force, CP as function of Mach and α, power-on and power-off; Mach 0.01-25; effects of fin sweep, fin airfoil, nose shape and nose/fin bluntness in the transonic-hypersonic branches; eight fin sections (hexagonal, NACA, double wedge, biconvex, blunt-base hexagonal, single wedge, rounded, square); launch lug, rail guide/shoe drag ("particularly accurate"), protuberances (missile raceways, camera shrouds, fin brackets: four types). Subsonic CP: standard Barrowman (Centuri TIR-33) or **"Rogers Modified Barrowman"**, which "includes a more accurate body normal force slope ... by including the influence of the body tube cylinder (left out of the Barrowman method), includes the body in the presence of the fins interference factor (Kbf) (left out of the Barrowman method), and includes body viscous crossflow using the Jorgensen method for the forward movement of the CP with angle of attack". Skin friction: laminar-transition-turbulent with flat-plate transition Reynolds number 500 000, option *All Turbulent*; eight sand roughness settings. For Mach 3+ rockets the manual recommends All Turbulent and Rough Camouflage Paint "for a more accurate altitude prediction" because thermal damage trips the flow.

**Calibration.** The web site: "The RASAero aerodynamic prediction methods and the RASAero software have been calibrated against NACA and NASA wind tunnel model data, free-flight model data and sounding rocket data, missile aerodynamic data, and professional engineering method missile aerodynamic analysis programs, against which in comparison tests RASAero has demonstrated equivalent numerical accuracy." **Part of the calibration target is therefore other codes' output [C]**. The data set Rogers publishes for comparison: NACA RM A53D02 (James & Carros 1953, free-flight CD0 of a fin-stabilised body, fineness 10, Mach 0.6-10), NASA TN D-4013 and D-4014 (ARCAS), NASA TR R-100 (Stoney 1961), Vought AST/E1R-13319 (Aerobee 150A performance summary 1961).

**Published accuracy [V].**
- Web site: over comparisons with barometric, optical, accelerometer and GPS data, **the mean error of the simulated apogee was 3.47 %, 80.6 % of flights within ±10 %, 41.7 % within ±5 %** (the number of flights is not stated; 29/36 and 15/36 would reproduce the percentages).
- Manual: Example Rocket 1 (I205, barometric altimeter): -2.22 %; Full Metal Jacket flight 3 (optical): +2.08 %; AeroPac 104K Carmack Prize sustainer (GPS): **+8.72 %** (113 786 ft predicted vs 104 659 ft). The manual also reports -9.25 % in parachute descent time.
- ARCAS slides: CP and CD against NASA TN D-4013/4014 (Mach 0.6-4.63): qualitative ("very accurate" supersonic CP Mach 1.5-3; CD "compares pretty well" with the short model and "very well" with the long); the slides themselves note the Barrowman method was *more* accurate than the Rogers modification on these two models and that the long model's tunnel CP moves *forward* in the transonic band, "why you want ... 2.0 calibers stability margin at supersonic Mach numbers to cover for possible CP mispredictions".
- **No numeric table of CNα, CP or CD error versus Mach is published**; the only quantitative statements are flight apogees.

**Use for Bowshock.** A comparison point only (docs/rasaero-comparison.md). It is calibrated partly to other codes, undocumented, and its documented accuracy is apogee-level; it is not "truth" for any term.

### 2.6 OpenRocket (S. Niskanen, Helsinki Univ. of Technology, 2009; "Extended Barrowman")

**Build-up.** Barrowman 1967 for CNα and CP of nose, transitions, fins (fin lift in the Diederich form with compressibility, Niskanen eqs. 3.37-3.40, and the fin-body interference K_fb = 1 + r/(s+r) subsonic), extended with: body lift by crossflow `CN = eta*Cd_n*(A_plan/A_ref)*sin^2(alpha)` (Galejs/Niskanen constant 1.1 in the thesis); fin stall at 20°; Busemann third-order supersonic fin terms; Reynolds/roughness-limited friction (Schlichting, Hoerner), compressibility corrections of friction, base drag (Fleeman), nose pressure drag tabulated (Hoerner, Stoney), fin LE/TE drag (Hoerner); launch-lug and rail-button drag; **transonic by a fifth-order polynomial** blending subsonic and supersonic values (the OSU thesis could not find where the coefficients come from). Interference drag and fin-tip vortices ignored ("small compared to"). 6-DOF with wind turbulence.

**Calibration.** None of its own: formulas from the literature; the thesis validated *after the fact*. (Recent versions add user CSV lookup tables for CD(M, α) and Cn, Cm, Cp that *replace* the Barrowman results entirely: "you cannot mix lookup table data with Barrowman calculations".)

**Published accuracy (Niskanen thesis, chapters 6-7).**
- Apogee: simulated altitude of a subsonic rocket "with an accuracy of approximately 10-15 %": small model rocket +16 % (B4-4) and +7 % (C6-3) against flight, RockSim +24 %/+19 %; HyperLOC 835 hybrid flight **-16 %** (RockSim -12 %); descent speed errors 7 % and 13 %. No supersonic flight data were available; "expected ... reasonably accurate up to Mach 1.5".
- **Wind-tunnel data of the ARCAS (the model of NASA TN D-4013/4014, 104 cm, 4 trapezoidal double-wedge fins) [M]**: CD0 follows the experimental shape but is **too high at higher supersonic Mach** (boattail, fin airfoil and transonic dip not modelled); **CP matches to within a few percent at subsonic speeds and is "quite reasonable up to about Mach 1.5"; at higher supersonic Mach "the estimate is too pessimistic" (his words, shown in his Fig. 6.7a; I did not read the direction off the plot)**; **CNα "notably lower than the experimental values" for reasons unknown, although Barrowman obtained 6 %**. The thesis's own conclusion: CP and CD "simulated with an accuracy of approximately 10 % at subsonic velocities".

### 2.7 RocketPy (Ceotto, Schmitt, Alves, Pezente, Carmo; J. Aerosp. Eng. 34(6), 2021)

**Build-up.** 6-DOF flight code with weather-reanalysis winds. Aerodynamics: **nose cone, planar fins, tube fins, tail by the Barrowman method** (fin-body interference factors included; airfoil CL curve optionally replaces flat-plate lift); **drag is not computed**: the user supplies `power_on_drag` and `power_off_drag` as Mach-dependent tables (or scalars), the provenance of which is the user's (CFD, wind tunnel, another code); tube fins are "used unchanged at every Mach number... do not rely on the model above about Mach 0.8" and have no friction or pressure drag; `GenericSurface` accepts arbitrary tabulated coefficients. I did not find documentation of a compressibility correction to the Barrowman terms.

**Calibration.** None in the aerodynamic model; the drag tables are inputs.

**Published accuracy.** Abstract: "validated for three rockets developed by different universities, with apogee predictions showing deviations of the order of 1 % when compared to actual flight data" **[V,M]** (data: Valetudo/Keron, NDRT 2020 L1395 launch vehicle, EPFL/ERT Kaltbrunn K828, all public in the RocketPaper repository). Since the drag tables are inputs, **this validates the dynamics and not the aerodynamic estimate**. In the Valetudo dispersion notebook the drag curve is multiplied by 0.9081/1.05 = 0.865 with σ = 0.033 (3.8 % relative) and the measured apogee (860 m) is the quantity reported; the same notebook comments "Multiplier for rocket's drag curve. Usually has a mean value of 1 and a uncertainty of 5 % to 10 %". The multiplier 0.865 *is* a drag calibration to the flight, buried in the example.

**RocketPy's Monte Carlo** draws each parameter once per simulated flight from a normal (or a discrete set), runs the flight, and accumulates apogee and landing points: Box-style, uncertainty σ chosen by the user; a rejection-sampling speed-up for the weather ensemble is the paper's novelty.

### 2.8 Barrowman (J. S. Barrowman, 1967; J. Barrowman & J. Barrowman, Centuri TIR-33 / NARAM-8, 1966)

**Build-up.** CNα and CP of each component (nose: CNα = 2, CP 0.466 l_n ogive, 2/3 cone, 1/2 parabolic; conical transition `2[(d_d/d_n)² - (d_u/d_n)²]`; trapezoidal fin set `4n(s/d)²/(1+sqrt(1+(2 l_m/(l_r+l_t))²))` times K_fb), summed; body tube lift neglected; incompressible, small α. The 1967 dissertation also covers supersonic CNα (Busemann etc.), roll forcing and damping, pitch damping and drag (Mach 2-8).

**Non-linear and interference treatment.** None for the model-rocket (1966) form besides K_fb; the 1967 dissertation: Busemann third-order expansion for the supersonic normal-force terms on fins, tail-body interference factors from slender-body theory (his ref. 23) with the supersonic interference "in the form of curves" (his Fig. 3-9). Known omissions: body lift, nose/tail normal force beyond slender-body, viscous crossflow, fin-tail downwash on very long bodies. Rogers' slides: "Barrowman left off additional normal force at the nose and the tail, but since he missed additional normal force at both ... more accurate methods will in many cases produce surprisingly small changes in the CP".

**Calibration.** None; theory only, checked against data.

**Published accuracy (dissertation, section 5, measured wind-tunnel data) [M].**
- Aerobee 350 (sounding rocket), Mach 2-8: CNα maximum deviation **7.83 %**, CP maximum deviation **1.18 %** (of position), tunnel accuracy "about 6 %".
- Tomahawk: roll-forcing derivative average deviation 7.54 % (the M 1.5 value "is no good").
- Basic Finner: roll-damping derivative 5.68 %.
- **Aerobee 150A drag coefficient: maximum deviation 8.52 %** (Mach range 2-8 as described; test Reynolds numbers used).
- Conclusion: "within ten percent of the experimental data" **between Mach 2 and 8; "the lack of subsonic experimental data prevents any concrete conclusions ... at subsonic speeds"**.
- Independent check on ARCAS tunnel data (Niskanen 2009, above): CNα much lower than data in OpenRocket's implementation; CP within a few percent subsonic.

### 2.9 Side-by-side

| | Missile DATCOM | AP93-AP09 | ONERA MISSILE | FOI/FFA | RASAero II | OpenRocket | RocketPy | Barrowman |
|---|---|---|---|---|---|---|---|---|
| Published method? | yes, per term | yes, per term | structure + databases | structure only | **no** | yes (thesis) | partly (docs, paper) | yes |
| Fitted to data? | empirical correlations from databases; incrementing | databases (Tri-Service, base, CFD-smoothed) + trial-and-error factors | wholly (S3MA, DFVLR databases) | unknown | yes, including to other codes | no | no (drag input) | no |
| Nonlinear α | crossflow + equivalent angle of attack | crossflow + K(α) + wing nonlinear tables | crossflow + equivalent angle with vortices | slender-body + crossflow [S] | Jorgensen crossflow (stated) | crossflow + Busemann + stall | Barrowman (linear) | linear |
| Interference | K_W(B) empirical, K_B(W) slender-body, line vortices | SBT + empirical ΔK(α,M) | databases | – | K_bf (stated) | K_fb subsonic only | Barrowman K_fb | Barrowman K_fb |
| Transonic | separate fin/body methods, linear fairing | Euler-derived look-ups, hybrid | databases to M 0.4 | – | undocumented, linear blend seen in output (OSU) | 5th-order polynomial | none documented | none |
| Best published CNα accuracy | ±20 % criterion; per-configuration −3…+79 % | avg 3.4-7.5 % | not tabulated | – | not tabulated | too low on ARCAS (reason unknown) | n/a | 7.8 % max (Aerobee 350, M2-8) |
| CP accuracy | 7.3 % L (one case); XCP ≤5 % after SECM | goals ±4 % L; achieved 4.1-7.4 % (projectiles), 2 % (Ref. 70) | ≤0.1 cal (one case) | – | qualitative | few % subsonic, ≤ Mach 1.5 | n/a | 1.2 % (Aerobee 350) |
| CD/CA accuracy | ±10 % criterion; −48…+28 % on one projectile; 17-21 % mean (DSTO) | 6-7 % avg; 40 % spikes M 0.8-0.9 | n/a | – | apogee 3.5 % mean [V] | ~10 % subsonic; high at M>2 | n/a (input) | 8.5 % (Aerobee 150A) |
| Evidence quality | developer count + independent checks (n small) | author tables, tuned on same configs | author figures | none | vendor | thesis, 3 flights + 1 tunnel model | 3 flights | thesis, 3-4 vehicles |

### 2.10 What this means for Bowshock (lessons, in order of importance)

1. **Fix physics before correcting.** Where DATCOM, AP and OpenRocket disagree with data by tens of percent in a *consistent* direction, the cause is a missing or mis-modelled term (Wu's 30-48 % CA deficit; OpenRocket's high-Mach CD excess from boattail and airfoil; Bowshock's current -9…-34 % from missing fin trailing-edge base and junction drag). A multiplier on total drag would hide it and fail for the next rocket.
2. **Error is by configuration and by Mach band.** Treat the configuration as the unit of independence (random effect), and the Mach band as the unit of the error scale. Both are visible in every table above.
3. **The transonic band needs a separate, honest, larger uncertainty.** Published codes agree on this (AP09 155 mm CA 40 %, DATCOM CMα +81 %, OpenRocket/RASAero fit a polynomial or linear blend).
4. **CP must be judged in calibres** (±0.1-0.4 cal), not in % body length (±4 %).
5. **An apogee/landing budget must be computed by trajectory integration** (errors cancel, dwell time weights bands).
6. **No published code gives a calibrated uncertainty**; this is an open niche, and the closest precedents are DATCOM's incrementing and Wu's SECM.

---------------------------------------------------------------------------------------------------------------------------------------

## 3. Short consolidated table: published accuracy by Mach band (measured data only)

| Quantity | Subsonic (M < 0.8) | Transonic (0.8-1.2) | Supersonic (1.2-4) | Source |
|---|---|---|---|---|
| CA / CD0 | AP09 155 mm: 3-17 % (M 0.5-0.7); DATCOM (Wu): +14…+28 %; OpenRocket ≈10 % | AP09: **40-42 %** at M 0.8-0.9, 1-9 % at 1.0-1.2; DATCOM (Wu, α = 0): −36…−48 % at 1.05-1.2; DSTO M 0.95: 21 % mean | AP09: 0.3-6.4 % (M 1.2-1.7); Barrowman 8.5 % (to M 8); DATCOM (Wu, α = 0): −29…−40 %; DSTO M 4.5: 17.5 %; OpenRocket: too high at high M | sections 2.1, 2.2, 2.6, 2.8 |
| CNα | AP09: 1-4 % | AP09: 9-13 %; DATCOM (Wu) CN at 6°: +54…+79 % | AP09: 1-9 %; Barrowman ≤7.8 %; TR 1307 ±10 % (lift); DATCOM (Wu): −3…+38 % | same + NACA Rep. 1307 |
| CP | AP09: 1.5-5.9 % L (M 0.5-0.9) | AP09: **10-13 % L** at 1.0-1.3 | AP09: 4-8 % L; Barrowman 1.2 %; TR 1307 ±2 % L; ONERA ≤ 0.1 cal | same |

---------------------------------------------------------------------------------------------------------------------------------------

## 4. Part B. Bowshock's own algorithm: design overview

**Name:** Bowshock Calibrated Build-up (BCB). **Principle:** *physics first, data second, honesty third*. Three layers:

```
Layer 1  PHYSICS BUILD-UP     every term = best published method, no tuned constants (section 5.1)
Layer 2  CALIBRATION          <= 16 named factors on published terms, Gaussian priors centred on "no change",
                              physical bounds, hierarchical Bayesian fit (section 5.2-5.4); only data-identified
                              factors move; the others keep their prior
Layer 3  MODEL-FORM UNCERTAINTY  per quantity (CD0, CNa, CP) x Mach band: residual random effect + Gibbs-kernel GP in Mach,
                              inflated outside the training domain (section 5.5); sampled once per simulated flight (section 7)
```

Everything is evaluated by leave-one-configuration-out CV and a sealed hold-out (section 6).

### 4.1 Where this differs from what exists
- Missile DATCOM's "incrementing" and Wu et al.'s SECM correct *one configuration family* to *its own* tunnel data. BCB fits *across* configurations and reports what to expect on a *new* one.
- AP/ONERA embed data in the method with no uncertainty quantification. BCB keeps methods and data separate and reports uncertainty explicitly.
- RASAero/OpenRocket/RocketPy give point estimates. BCB gives a distribution.

---------------------------------------------------------------------------------------------------------------------------------------

## 5. Part B. The model

### 5.1 Layer 1: term-by-term best published method (status in the repo from docs/aero-references.md)

| Term | Best published method (candidate) | Where used elsewhere | Bowshock status / action |
|---|---|---|---|
| Nose wave drag, M > 1 | exact Taylor-Maccoll cone; SOSET for ogives (Syvertson & Dennis NACA Rep. 1328; Jackson, Sawyer & Smith NASA TN D-4865) | AP, DATCOM | have (blunt_nose, taylor_maccoll, shock_expansion); verified against Sims [T], Stoney [M], Syvertson & Dennis [M] |
| Nose/body drag, M 0.8-1.2 | Stoney TR R-100 free-flight collection; Chaussee/Euler look-up (AP); DATCOM 4.2.3.1 | AP, DATCOM | tabulated Stoney values to Mach 0.8, bridge unvalidated: **band with almost no data** |
| Skin friction | Van Driest II turbulent, Blasius laminar, Hoerner roughness limit (Re_crit transition), Re_x on each component's own length | DATCOM (Van Driest II), AP (Van Driest) | have flat-plate Cf with compressibility factor (Hoerner); Van Driest II is the published best: **candidate replacement**; the ANF note shows data friction 12-14 % above the adiabatic-wall value (cold wall) |
| Base drag | Love NACA TN 3819 base pressure vs Mach; Hoerner `0.029/sqrt(Cf)` subsonic; DATCOM NWL-TR-2796; AP NSWC database | all | currently Fleeman `0.12+0.13M²`, `0.25/M`: replace by Love/Hoerner (one coherent curve); calibrate amplitude only (factor κ_b) |
| Power-on base | AP02 "improved power-on base drag" and base bleed (NSWCDD/TR-01/108); Hoerner | AP | to implement from the AP02 report (published; not yet read in depth) |
| Boattail | SOSE, Wu & Aoyama (transonic) | AP, DATCOM | Barrowman area-only; **missing**, large for boat-tailed rockets (OpenRocket's high-Mach CD excess on ARCAS) |
| Body CNα, nose | Barrowman/slender body; Jorgensen NASA TR R-474 (body alone), MBB charts below M 1.2, SOSE above | DATCOM, AP, RASAero (Jorgensen) | nose CNα done (docs row 17: supersonic carry-over onto the cylinder); body crossflow = Jorgensen, have |
| Fin CNα alone | Diederich NACA TN 2335 (subsonic); finite-span supersonic linear theory (Mach-box) | DATCOM, AP (3DTWT) | have |
| Fin-body K_W(B), K_B(W) | **Pitts-Nielsen-Kaattari NACA Rep. 1307** slender-body charts; DATCOM empirical upwash (AIAA 96-3395); Tri-Service ΔK(α, M) (AP93) | all | currently own fit `w`: **replace by TR 1307 charts**; α-dependence from Tri-Service (Allen, Shaw & Sawyer, AIAA 89-0478) later |
| Fin CP | Mach-box centroid (supersonic), quarter-chord MAC (subsonic) | DATCOM 4.1.4.2 | have |
| Fin wave + LE + TE base | Ackeret/linear theory; Hoerner LE; Love TE base | DATCOM, AP | have; **blunt-TE base and fin-section effects are the dominant remaining CD0 deficit on ANF/ARCAS** |
| Fin root junction / buried friction | **Mandell, Caporaso & Bengen (1973), via Box et al. 2009 eq. 44: `CD(i) = 2 Cf (1+2 t/c_m) 4n (A_fp − A_fe)/(π d²)` (friction on the fin area inside the body)**; Hoerner ch. VIII junction drag (negative for t/c < 8 %: unusable) | DATCOM (interference), Box | **absent in Bowshock**; implement; then calibrate its multiplier (prior mean 1) |
| Launch lug, rail button | Hoerner / Gowen-Perkins NACA TN 2960 | | have; **no measured data: prior-only uncertainty** |
| α-dependence of CN, CD | Allen-Perkins NACA TR 1048 / Jorgensen crossflow; fin Busemann | all | have; CD(α) multiplier is own estimate (prior-only) |
| Roughness at high Mach | Hoerner/Schlichting rough-wall limit; DATCOM 4.1.5.1 | | partially; prior-only |

### 5.2 Layer 2: the correction factors

**Structure.** Each factor θ_{t,b} multiplies one named published term t in one Mach band b: `term_t(M) → (1 + Σ_b w_b(M) θ_{t,b}) · term_t(M)`, with C²-smooth partition-of-unity band weights w_b(M) (cubic B-spline hats; transonic band overlapping 0.8-1.3) so Monte Carlo draws never create steps. CP gets additive shifts in calibres.

**Bands.** B1 M < 0.6 (incompressible), B2 0.6-0.9, B3 0.9-1.3 (transonic), B4 1.3-2.5, B5 2.5-4, B6 > 4 (extrapolation band; no free factor, uncertainty only).

**The parameter list** (log-scale priors are N(0, s²) on θ, truncated to the bounds; "free in phase 1" means data-identified now):

| # | Factor | Scales | Band(s) | Prior s | Bound | Identified by | Phase |
|---|---|---|---|---|---|---|---|
| 1 | κ_f | body + fin skin friction (cold wall, roughness, transition) | all | 0.08 | ±0.25 | ANF, ARCAS fins-off, R-100 bodies | free |
| 2 | κ_b4 | base drag amplitude (Love/Hoerner curve shape fixed) | B4, B5 | 0.15 | ±0.40 | ANF (base included), R-100; ARCAS excludes the base annulus (corrected CA) and so does **not** identify it | free |
| 3 | κ_b3 | base drag amplitude | B3 | 0.25 | ±0.50 | ARCAS D-4013, A53D02 | prior-only until data |
| 4 | κ_w | fin wave + LE drag | B4, B5 | 0.10 | ±0.30 | ANF, ARCAS fins on-off | free |
| 5 | δ_j | buried-root friction (Mandell form, prior mean 1) | all | 0.5 (mean 1) | [0, 2] | ANF/ARCAS fins on-off, A53D02 | free after implementing |
| 6 | κ_t | transonic drag-rise increment above M_crit | B3 | 0.20 | ±0.50 | ARCAS D-4013, A53D02, R-100 | prior-only |
| 7 | Δ_Mdd | drag-divergence Mach shift | B3 | 0.03 | ±0.08 | same | prior-only |
| 8 | κ_α | CD(α) factor | all | 0.15 | ±0.4 | none public yet | prior-only |
| 9 | κ_lug | lug and rail-button drag | all | 0.50 | ×0.2-×3 | none | prior-only |
| 10 | κ_nf2 | fin CNα (Diederich) | B2 | 0.07 | ±0.20 | TR 1307 configs, ARCAS D-4013 | prior-only |
| 11 | κ_nf4 | fin CNα (finite-span supersonic) | B4, B5 | 0.07 | ±0.20 | ARCAS D-4014, ANF, TR 1307 | free |
| 12 | κ_nb | nose + body CNα | all | 0.10 | ±0.25 | ARCAS fins-off (one configuration) | prior-only until a second body-alone set is added |
| 13 | κ_cw | fin-body carry-over K_B(W) amplitude | all | 0.10 | ±0.25 | TR 1307 configs | prior-only until TR 1307 charts are in |
| 14 | Δ_cpf2 | fin CP shift (fraction of MAC) | B2 | 0.03 | ±0.08 | ARCAS D-4013, ANF subsonic | prior-only |
| 15 | Δ_cpf4 | fin CP shift (fraction of MAC) | B4, B5 | 0.03 | ±0.08 | ARCAS D-4014, ANF | free |
| 16 | Δ_cpn | nose/body CP shift (cal) | all | 0.10 | ±0.30 | ARCAS fins-off | prior-only |

**Why these are enough.** Dispersion needs three things from aerodynamics: how much energy drag removes on ascent (CD0 in each Mach band), how fast the rocket weathercocks and recovers (CNα, CP), and speed at rail exit (CD at low Mach). Everything else (roll, damping, α-drag) is second order for landing dispersion. Factors that the present data do not identify (rows 3, 6-10, 12-14, 16) stay at their prior; five are free now (rows 1, 2, 4, 11, 15), a sixth (row 5) once the buried-root term exists: **they do not remove the uncertainty, they carry it**.

**Linearity (the practical point).** `Aero` already returns drag split into friction, pressure, base, fins, protuberances (`DragBreakdown`) and normal force per component (`ComponentAero`). Drag and CNα are *sums* of terms, so for fixed geometry and Mach the model is linear in the factors: `CD(θ) = Σ_t (1+θ_t) D_t`, `CNα(θ) = Σ_k (1+φ_k) N_k`; CP is a ratio but linear to first order: `x_cp(θ) ≈ x_cp0 + Σ_k φ_k N_k (x_k − x_cp0)/N_tot + Δ`. So **the design matrix is the existing breakdown evaluated once at each data condition**; the fit needs no iterative calls to `Aero` and runs in milliseconds, inside `cargo test`.

### 5.3 The statistical model (hierarchical, Gaussian)

For quantity q ∈ {D, N, P}, configuration c, data point i (Mach M_i):

```
r_ci = [y_ci - ŷ_ci(0)] / s_q(y_ci)               s_D = y (relative), s_N = y (relative), s_P = 1 cal  (additive)
r_ci = x_ci^T θ_q  +  b_c  +  g_c(M_i)  +  ε_ci
θ_q  ~ N(0, diag(s²))  truncated to bounds        (physical prior, centred on "no correction")
b_c  ~ N(0, τ_{q}²)                                 configuration random effect: model-form error that all points of one rocket share
g_c  ~ GP(0, k_Gibbs)                               smooth in Mach, per configuration (section 5.5)
ε_ci ~ N(0, σ_ci²)                                  data uncertainty of the source (digitisation + report's stated accuracy) + small floor
τ_q  ~ half-normal(scale = literature prior, section 5.5)   (Gelman 2006)
```

x_ci is the vector of band-weighted term values (derivative of the prediction with respect to θ). Because all pieces are Gaussian and linear, the posterior of θ given (τ, σ) is closed form: `P = (S⁻¹ + Σ_c X_cᵀ Σ_c⁻¹ X_c)⁻¹`, `θ̂ = P Σ_c X_cᵀ Σ_c⁻¹ r_c`, with `Σ_c = σ²I + τ²11ᵀ + K_g`. Hyperparameters (τ_q, g-scale, σ floor) are set by maximising the marginal likelihood (REML) with the half-normal prior as a penalty, or, if desired, sampled with HMC. Outliers (digitisation slips): Student-t residuals as a robust alternative.

Quantity-to-quantity correlation (e.g. a configuration that is CD-high is often CNα-high through a shared geometry error): 3×3 correlation of the b_c with an LKJ(η = 4) prior (Lewandowski-Kurowicka-Joe 2009), i.e. shrunk strongly to independence until there are enough configurations.

### 5.4 Fitting method, step by step

1. **Adapters.** One adapter per dataset maps a published number to the model quantity it truly corresponds to (the repo's harness already does this carefully: ARCAS `C_A,corr` excludes base-annulus force and is compared with `total − base`; ANF CD0 includes base; CNα is the secant 0-4°). Each adapter writes: conditions (Mach, Re, geometry, finish), quantity, value, σ (source accuracy, digitisation), config id, split label.
2. **Design.** Run `Aero` at each condition once with the breakdown (no perturbation).
3. **Hyperparameters.** REML over (τ_q, σ-floor, g-scale), with half-normal priors; if n_config(q, band) < 4, *do not estimate* τ: use the literature prior as is.
4. **Posterior** of θ (closed form), then truncate draws at the bounds; **if more than 5 % of posterior mass sits at a bound for any factor, stop: the physics has a gap there.**
5. **Diagnostics before acceptance:** residuals versus Mach, fineness, Reynolds number, fin aspect ratio, boattail ratio per configuration; any systematic pattern is a physics gap, not a new parameter.
6. **Write `calibration.json`** (factor means, posterior covariance, hyper-parameters, band definitions, dataset ids and SHA-256 of each data file, code version). `Aero` reads it; a flag disables it (physics-only output remains available and is what the UI should show by default beside the calibrated one).

### 5.5 Model-form uncertainty per quantity and Mach band

After calibration, what remains is the **model-form error for a new rocket**. For quantity q at Mach M:

```
δ_q(M) = b_q + g_q(M)        sampled once per simulated flight,  Σ_ij = τ_q(M_i) τ_q(M_j) · Gibbs(M_i, M_j; ℓ(M))
Gibbs(x,x') = sqrt(2 ℓ(x) ℓ(x') / (ℓ(x)² + ℓ(x')²)) · exp( −(x−x')² / (ℓ(x)² + ℓ(x')²) )       (Rasmussen & Williams 2006, §4.2.3: positive-definite, non-stationary)
ℓ(M) = 0.25 in the transonic band (changes fast), 0.8 elsewhere
```

evaluated on ~25 Mach nodes and interpolated (monotone cubic). The total predictive variance of a quantity for a new rocket is `τ_q(M)² + σ_floor² + xᵀ P x` (parameter uncertainty).

**Prior scales (literature, to be replaced by the LOCO-estimated values as data arrive).** Log-space scales for D and N; calibres for P:

| Quantity | B1-B2 (M<0.9) | B3 (transonic) | B4-B5 (M 1.3-4) | B6 (>4) | Basis (section) |
|---|---|---|---|---|---|
| CD0 (log) | 0.10 | 0.25 | 0.12 | 0.20 | Box 2011 σ_CD 0.10 (CA 0.20); RocketPy 5-10 %; Niskanen ≈10 % subsonic; AP09 transonic CA 40 %; Barrowman 8.5 %; Bowshock now −9…−34 % |
| CNα (log) | 0.08 | 0.15 | 0.10 | 0.15 | Barrowman 7.8 %; TR 1307 ±10 %; Moore ±10 %; Box 0.10; ARCAS now +5…+16 % |
| CP (cal) | 0.25 | 0.50 | 0.35 | 0.60 | TR 1307 ±0.02 L; ONERA ≤0.1 cal; AP09 transonic 10-13 % L; Rogers' 1-cal supersonic margin advice; Bowshock now ±0.0-0.9 cal |

**Extrapolation inflation (Roy & Oberkampf 2011 extrapolate the validation-domain model-form uncertainty to the application domain by regression; Oberkampf's later talks add that large extrapolations should rest on physics, not statistical, inference [S]).** For each rocket compute a standardised distance d to the training set in the feature space (log body fineness, nose fineness, fin AR·β, span/d, fin sweep, boattail ratio, Re_L, Mach); `τ → τ·(1 + 0.5·min(d, 3))`. Components with **no validation data** (tube fins, pods, strap-ons, boattail+fin combinations, power-on above Mach 2, rockets with canards) use the prior ×1.5 and the UI marks the result "unvalidated".

**Calibrating the uncertainty itself.** From the LOCO residuals compute the empirical coverage of the 68 % and 90 % intervals per quantity and band; if coverage is outside the binomial tolerance, inflate τ by the Jackknife+ factor (Barber, Candès, Ramdas & Tibshirani 2021) instead of tuning by hand; PIT histograms and the interval score (Gneiting & Raftery 2007) are reported.

---------------------------------------------------------------------------------------------------------------------------------------

## 6. Overfitting guards, datasets, and evaluation

### 6.1 Guards (all must hold)
1. **Parameter budget.** Free factors ≤ ½ × the number of *independent configurations* that identify them; check with the effective number of parameters `p_eff = tr(hat matrix)` from the posterior; the nominal 16 reduces to about 5 free ones with today's data.
2. **Physical meaning and bounds.** Each factor multiplies one published term, bounded by the *spread among published methods for that term* (e.g. base drag: Love vs Hoerner vs Fleeman ≈ ±30 %). Bound-hugging is an alarm.
3. **Shrinkage to "no correction".** Priors are centred on θ = 0 (δ_j on 1); data must pay for every departure.
4. **Group-structured cross-validation.** Leave-one-configuration-out (LOCO). Random k-fold on points is forbidden: Mach points of one rocket are strongly correlated, and random folds leak (Roberts et al. 2017). Hyperparameters are re-estimated *inside* each training fold (nested). A factor group is kept only if the LOCO expected log predictive density improves by ≥ 2 standard errors (Vehtari, Gelman & Gabry 2017).
5. **Sealed hold-out.** A set of configurations never seen during term development or fitting, evaluated once per model version (section 6.3); after one look at it, it is "burned": the next version needs new sealed data (Dwork et al. 2015, reusable holdout).
6. **Development data are not validation data.** ARCAS, ANF, Stoney and Syvertson-Dennis have been inspected while developing the physics terms; their LOCO scores are optimistic. Report them as "development", not "validation".
7. **No calibration to model output.** RASAero, OpenRocket, Cart3D or other codes are comparison points (docs/rasaero-comparison.md). CFD may enter, if at all, as a separate low-weight channel with its own inflated discrepancy (Kennedy & O'Hagan 2000, multi-fidelity), never as truth.
8. **Residual structure ⇒ fix the physics.** If residuals correlate with a geometric feature, add the missing physics term, not a factor.
9. **Reproducibility and regression.** `calibration.json` embeds data hashes; CI fails if a data file changes without a re-fit, or if the LOCO score regresses.

### 6.2 Identifiability note
Kennedy & O'Hagan-type calibration is known to confound the calibration parameters with the discrepancy (Brynjarsdóttir & O'Hagan 2014). Two mitigations are built in: (i) θ are few and each scales a *different* published term with a *different* Mach/geometry signature (friction ∝ wetted area/Re, base ∝ base area, wave ∝ fin thickness²/β, junction ∝ buried area), and datasets with *and without* fins (ARCAS fins off/on) separate them; (ii) the configuration random effect absorbs what θ cannot be blamed for, and the posterior correlation matrix of θ is stored, so draws respect the confounding.

### 6.3 Datasets: training, development, sealed

| Dataset | Content | Measured? | Config count | Used for | Role | Citation |
|---|---|---|---|---|---|---|
| ARCAS short/long, M 0.6-1.2 and 1.5-4.63 | CA (corr.), CNα, CP, fins on/off | [M] tunnel | 2 | factors 1-2, 4-5, 11-12, 15; CP check | **development / training** | NASA TN D-4013 (Ferris 1967); TN D-4014 (Babb & Fuller 1967) |
| Basic Finner (ANF) | CD0, CNα, CP, M 0.5-3 | [M] free flight + tunnel | 1 | same | **development / training** | Dupuis & Hathaway DREV-TM-9703 (1997) |
| Stoney bodies | zero-lift drag of many bodies of revolution | [M] free flight | ≈ 8 noses in the repo | nose and body drag shape, κ_f, κ_b | **development / training** | NASA TR R-100 (1961) |
| Syvertson & Dennis | measured ogive pressures | [M] tunnel | few | verification of SOSE terms | **verification** (not calibration) | NACA Rep. 1328 (1957) |
| Sims | cone pressure | **[T]** | – | exact check of Taylor-Maccoll | **unit test only** | NASA SP-3004 (1964) |
| **NACA RM A53D02** | CD0 of a fin-stabilised body (F=10), M 0.6-10, free flight | [M] | 1 family (several fins, noses) | CD0 across Mach, transonic drag rise | **sealed hold-out** | James & Carros 1953 |
| **Aerobee 150A** | performance summary, drag vs Mach | [M] flight/tunnel | 1 | CD0 supersonic | **sealed hold-out** | Vought AST/E1R-13319 (1961) |
| NACA Rep. 1307 comparison set | CN and CP of "a number of wing-body and wing-body-tail combinations", subsonic to supersonic (count to be taken from the report) | [M] tunnel | several | K_W(B), K_B(W) (factors 13, 10), CP | **training** for carry-over; 30 % of configurations **sealed** | Pitts, Nielsen & Kaattari (1957) |
| Tri-Service / NASA Langley | systematic tail-fin database, M 0.6-4.5 | [M] tunnel | a series of fin planforms (AR 0.25-4) × roll × deflection | K_W(B)(α) | Phase 3 (partly public via Allen, Shaw & Sawyer 1989) | AIAA 89-0478 (NTRS 19890038020) |
| Rocket flights | apogee, flight time, accelerometer CD(M) | [M] real flights | ≥ 6 public | system-level; PIT of apogee distribution | **level-3 hold-out** | Box et al. 2011 (1 flight: 3 539 vs 3 594 m); RocketPy RocketPaper (Valetudo 860 m; NDRT 2020; EPFL Kaltbrunn); Rogers' flights (apogee −2.2 %, +2.1 %, +8.7 %) |

The Tri-Service data and RocketPaper flights are the largest public sources found; AeroData's collection should extend this list. Flights cannot identify individual factors (thrust-curve, mass and CG errors enter) and are scored only on the final predictive distribution, and where an accelerometer record exists (Rogers' Violent Agreement SS Sustainer J530 flight: in-flight power-off CD from on-board accelerometer data, which I know only from a secondary paper quoting his web site [S]) the CD(M) deconvolution is used as a direct measurement of CD0 with its own noise model.

### 6.4 Evaluation protocol
1. **Level 1 (components).** LOCO on development data (ARCAS short, ARCAS long, ANF, individual Stoney bodies). Report per quantity and band: mean |log error|, RMSE, coverage of the 68/90 % intervals, interval score, against the baseline "physics-only with the literature-prior τ".
2. **Level 2 (sealed).** A53D02, Aerobee 150A, TR 1307 sealed subset. *Success criteria:* calibrated RMSE ≤ 0.8 × baseline RMSE in at least B4-B5; no band worse than baseline by more than one standard error (else revert that band to prior-only); 90 % coverage within the binomial tolerance for the number of held-out configurations.
3. **Level 3 (flights).** Run the dispersion MC on each public flight with its measured launch conditions; plot PIT of measured apogee and of landing offset against the predicted distribution; target |mean apogee error| ≤ 4 % (RASAero's claim), 90 % interval coverage within tolerance.
4. **Publish** the scorecard in docs with every release of `calibration.json`.

### 6.5 Own synthetic check of the overfitting guard (script in Appendix B)
Synthetic data with the structure of section 5.3: six band parameters, configuration random effect τ = 0.06, noise 0.03, 8 Mach points per configuration, LOCO scoring in log space; "none" = uncorrected physics; "ols" = least squares ignoring the group structure; "hier" = hierarchical shrinkage with marginal-likelihood hyper-parameters.

| configurations | none RMSE / cov90 | ols RMSE / cov90 | hier RMSE / cov90 |
|---|---|---|---|
| 4 | 0.107 / 0.83 | 0.095 / **0.58** | **0.070** / 0.80 |
| 8 | 0.098 / 0.88 | 0.073 / 0.71 | **0.062** / 0.86 |
| 16 | 0.101 / 0.87 | 0.060 / 0.84 | **0.057** / 0.89 |
| 32 | 0.101 / 0.88 | 0.059 / 0.87 | 0.058 / 0.89 |

With few configurations, ordinary least squares barely improves the error and badly under-covers; the hierarchical model improves the error and stays near nominal coverage (with 4 configurations still slightly low: estimating τ from 3 groups is shaky, which is why the design falls back to the literature prior when fewer than 4 configurations inform a band). The noise floor √(τ² + σ²) = 0.067. This is a synthetic result (assumption: the model is correctly specified) and demonstrates the mechanism only.

### 6.6 Illustration on the repository's real numbers (not a calibration)
`cargo test -p bowshock-sim --test validation_arcas_anf` (2026-12-08) gives errors of Bowshock against measured data: ARCAS corrected CA fins-off −28 / −29 / −21 / −15 % and fins-on −34 / −30 / −23 / −15 % at Mach 1.5 / 1.8 / 2.3 / 2.96; fin increment −45 / −33 / −29 / −16 %; ANF CD0 −9.4 % at Mach 1.056 and −13 % at 1.332, summary −18 % mean over six points (−21 % for Mach ≥ 1.5); with the Basic Finner's blunt trailing-edge base added by hand ("INFO" row) it becomes +11.7 / +8.7 % and −1 % mean. CNα: ARCAS +5…+16 % fins on, ANF 2-5 %; CP: ARCAS short 2.8 % mean, long 3.6 % mean (up to −0.9 cal at Mach 4), ANF 1.7-2.3 % mean. **Reading:** a one-signed, Mach-decreasing CA deficit in two unrelated configurations is a physics gap (trailing-edge base and fin junction), exactly the Wu/Missile DATCOM pattern; the calibration layer starts after those terms exist. Once they do, κ_b4, κ_w, δ_j and κ_f are the only drag factors the present data can identify.

---------------------------------------------------------------------------------------------------------------------------------------

## 7. Propagation into the dispersion Monte Carlo

**Today** (`crates/bowshock-sim/src/analysis.rs`): `Dispersion { cd_scale: 0.05, ... }` draws one `cd = 1 + 0.05·N(0,1)` per flight; no CNα/CP term; wind speed 1 m/s, direction 10°, rail 1°, thrust 3 %, mass 2 %, canopy CdA 10 %, deploy altitude 10 m.

**Proposed.** Per simulated flight k:
1. Draw the factor vector θ_k ~ N(θ̂, P) (truncate at bounds).
2. Draw the model-form fields for the three quantities on the Mach grid: `δ_D,k(M), δ_N,k(M), δ_P,k(M)` ~ correlated GPs (section 5.5), correlation matrix from the LKJ posterior.
3. Build the flight's aerodynamics: `CD_k(M,Re,...) = Σ_t (1+θ_{t,k}(M)) D_t · exp(δ_D,k(M))`; `CNα_k(M) = Σ (1+φ_k) N_k · exp(δ_N,k(M))`; `x_cp,k(M) = x_cp(θ_k) + δ_P,k(M)·d_ref`. These replace `cd_scale` (so drag is not double-counted); thrust, mass, wind, rail, canopy and deployment draws are independent of aerodynamics.
4. Run the 6-DOF (or 3-DOF) flight; record apogee, max speed, off-rail speed, stability margin minimum, landing point.
5. Output the usual ellipses/percentiles plus a **variance decomposition** (first-order Sobol indices or a simple tornado from one-at-a-time runs, with aerodynamics grouped as drag, normal force, CP) so a user sees whether the landing zone is dominated by wind, recovery or aerodynamics.

Use common random numbers and Latin-hypercube sampling across the aerodynamic draws (200-500 flights).

**What to expect (analytic check).** In a vertical drag-limited coast, with `k = ρ C_D A/(2m)` and `u = k v²/g`, the apogee is `h = ln(1+u)/(2k)` and the relative sensitivity is

```
d ln h / d ln C_D = −1 + u / ((1 + u) ln(1 + u))
u = 1 → −0.28,   u = 2 → −0.39,   u = 3 → −0.46,   u = 5 → −0.53,   u = 10 → −0.62
```

(verified numerically; constant density). A 3-inch, 3 kg rocket at 300 m/s has u ≈ 4 (a 10 kg, 4-inch one about 2), so a 10 % CD error moves the apogee 4-5 %, a 25 % transonic uncertainty over only part of the flight moves it a few percent. The lateral landing offset is dominated by wind drift under the recovery system and by weathercocking at low speed, where CNα, CP and the damping and the off-rail speed enter: this is the reason the CP/CNα uncertainty must be in the Monte Carlo even though it changes apogee little.

**Interface sketch** (no code written): `AeroUncertainty { bands, tau[q][b], ell, corr3x3, theta_mean, theta_cov, inflation }` loaded from `calibration.json`; `AeroDraw` created per flight from an RNG, which `Aero`'s callers query (`drag_multiplier(M)`, `cn_multiplier(M)`, `cp_shift_cal(M)`). `DragBreakdown::scaled` and `Dispersion::cd_scale` show the existing hook.

---------------------------------------------------------------------------------------------------------------------------------------

## 8. Roadmap and decisions made without asking

**Decisions (overnight, reversible):**
1. Calibrate *terms*, not totals; hierarchical Bayesian linear model, not a black-box regressor: the data are too few (a handful of configurations) and extrapolation beyond them is the use case; Gaussian-process or neural residual models were rejected for Layer 2 (a GP is used only for the smooth Mach-dependent discrepancy, with a prior-fixed scale).
2. Configuration, not point, is the statistical unit.
3. Physics gaps listed in section 5.1 are fixed *before* any factor is fitted.
4. The literature priors in section 5.5 are placeholders and are labelled as such in the UI until replaced by LOCO estimates.
5. Calibrated and physics-only results are both kept; the calibration can be switched off.

**Phases.**
- **P0 physics:** TR 1307 K charts for `w`; Love/Hoerner base; blunt TE base; buried-root friction (Mandell); boattail pressure drag; Van Driest II; AP02 power-on base. Re-run the validations; expect ARCAS/ANF CD0 to move to ±10 %.
- **P1 infrastructure:** dataset adapters and `calibration.json`; breakdown export; LOCO harness (a `cargo test` that also prints the scorecard); free 5 factors.
- **P2 data:** AeroData's datasets and the list in 6.3; seal A53D02, Aerobee 150A, 30 % of TR 1307; extend free factors where identified.
- **P3 uncertainty into the Monte Carlo and the UI**, then flights as level 3; optional CFD channel and Tri-Service K(α).

---------------------------------------------------------------------------------------------------------------------------------------

## 9. Part C. Short survey: calibration and uncertainty of semi-empirical aerodynamic codes

| Work | What it does | Relevance |
|---|---|---|
| Moore et al., AP93-AP09 (1993-2008) | states accuracy *goals* (±10 % CA, CN; ±4 % body length CP) and reports per-configuration, per-Mach average errors | the only systematic error bands for a semi-empirical code; averages hide the transonic spikes; errors are not turned into uncertainties |
| Krieger & Williams, AIAA 81-1894 (1981) [NF], used in Vukelich et al. 1988 | derive the *required* accuracy of each coefficient from the performance parameters it feeds (CN, CM ±20 %, CA ±10 %) | the correct *principle* for setting τ: from the downstream sensitivity (our apogee/landing sensitivity, section 7) |
| Missile DATCOM configuration incrementing (1988) | user substitutes measured coefficients, the code computes and applies the correction to variants | published precedent for Layer 2, but per configuration family and without uncertainty |
| Wu et al., IOP MSE 612 (2019); Engineering Letters 27(4) | "system error compensation": measured Missile DATCOM bias of a projectile family applied to a sister projectile: CA error 30-48 % → < 3-5 % | shows that within-family bias is stable enough for a correction to work; transfer across families is not tested in the paper |
| Abeynayake & Agon, MODSIM 2013 | benchmarks Missile DATCOM, Cart3D, CFD++ against tunnel data, regime-wise | quantifies DATCOM error by regime; no calibration |
| Sooy & Schmidt 2005; Teo 2008; Paul et al. ARL-TR-9287 | code-to-code and code-to-tunnel comparisons | evidence only |
| Box, Bishop & Hunt, J. Aerosp. Eng. 24(1), 2011 | Monte Carlo of a 6-DOF rocket simulator; Gaussian multiplicative noise on CA (σ 0.2), CN (0.1), Xcp (0.05), CD (0.1) as "best estimates", drawn once per flight; measured landing inside the predicted 1σ ellipse for one L730 flight; simulated apogee 3 539 m vs 3 594 m, max speed 372.5 vs 335 m/s; doubling σ(CA) to 0.4 and 0.8 widened the landing ellipse mainly in one direction | the closest published predecessor of section 7; σ's are judgement, one flight, no band resolution; the simulated maximum speed is 11 % above the measured one (the paper does not say why; thrust or drag), a bias the zero-mean noise model does not represent |
| RocketPy (Ceotto et al. 2021; docs) | per-flight normal draws of parameters including `power_off_drag` and `power_on_drag` multipliers; example 0.9081/1.05, σ 0.033; text says 5-10 % typical | same family as Box; the drag multiplier is a hand calibration to one apogee |
| Kennedy & O'Hagan, JRSS B 63(3):425-464 (2001) | Bayesian calibration with a Gaussian-process **model discrepancy** and observation noise | the general framework; BCB is a low-dimensional, linear, term-structured special case |
| Brynjarsdóttir & O'Hagan, Inverse Problems 30:114007 (2014) | showing that omitting discrepancy biases parameters and that calibration parameters and discrepancy are confounded | motivates the configuration random effect and the stored posterior correlations |
| Roy & Oberkampf, Comput. Methods Appl. Mech. Eng. 200:2131-2144 (2011); Oberkampf & Barone, J. Comput. Phys. 217:5-36 (2006) | estimate model-form uncertainty from validation (area/validation metric), extrapolate it to the application domain by regression, and treat large extrapolations by physics, not statistics | basis for the extrapolation inflation in 5.5 |
| Smarslok, Culler & Mahadevan, AFRL-RQ-WP-TP-2013-0273 (2013) | Bayesian calibration of piston-theory/aerothermal models to tunnel data with a model-error term, a validation run held out (Run 30), and a Bayesian confidence metric for model selection | published example of Bayesian calibration + held-out tunnel run for an engineering aerodynamic model; authors note a Gaussian-process error would be preferable in practice |
| Vehtari, Gelman & Gabry, Stat. Comput. 27:1413 (2017) [NF]; Roberts et al., Ecography 40:913 (2017) [NF] | LOO-based model selection; cross-validation must respect group structure | guard 4 |
| Gelman, Bayesian Analysis 1:515 (2006) [NF]; Lewandowski et al., J. Multivar. Anal. 100:1989 (2009) [NF] | priors for variance components and correlation matrices | hyper-priors of 5.3 |
| Barber et al., Ann. Statist. 49:486 (2021) [NF]; Gneiting & Raftery, JASA 102:359 (2007) [NF] | jackknife+ intervals; proper scoring rules | coverage check and scorecard |
| Rasmussen & Williams 2006 [NF] | non-stationary (Gibbs) covariance | kernel of 5.5 |
| Kennedy & O'Hagan, Biometrika 87:1 (2000) [NF] | multi-fidelity: cheap code + expensive code with discrepancy | optional CFD channel |
| Dwork et al., Science 349:636 (2015) [NF] | reusable holdout: re-using a test set biases it | sealing rule |

**Gap.** I found no published work that (a) calibrates a rocket-geometry component build-up by hierarchical Bayesian regression on a held-out-by-configuration basis, or (b) feeds Mach-resolved model-form uncertainty of CD, CNα and CP into a landing-dispersion Monte Carlo.

---------------------------------------------------------------------------------------------------------------------------------------

## 10. Things I could not verify or fetch (and what that limits)

- FOI/FFA: only the LARV abstract; FOI-R--2618--SE only as search-engine snippets (the server's TLS failed from this machine). No FOI accuracy numbers.
- Krieger & Williams AIAA 81-1894, Vukelich & Jenkins AIAA-84-0388, the full text of Sooy & Schmidt (only page 1/abstract fetched): cited via other documents.
- Barrowman & Barrowman TIR-33 (1966) cited through Niskanen's bibliography; of the 1967 dissertation I read the comparison and conclusion chapters and searched the rest for method statements (NASA TM version).
- RASAero: no numerical CNα/CP/CD error table exists in the public material I found; the apogee statistics are the vendor's, with the number of flights unstated.
- Nielsen's tolerance line for CN is lost in the text extraction of NASA TM-100063; quoted lines are CM and CA.
- Bibliographic details marked [NF] in section 9 are from memory and should be checked before they are cited in a document.
- The Tri-Service database proper is not public; only analyses of it are.
- Sims (SP-3004) is an exact numerical solution, not a measurement: the repo's `nose_validation` test uses it correctly as a verification case.

---------------------------------------------------------------------------------------------------------------------------------------

## 11. References with URLs

**Codes: Missile DATCOM**
- S. R. Vukelich, J. E. Jenkins, "Missile DATCOM: Aerodynamic prediction of conventional missiles using component build-up techniques", AIAA-84-0388 (1984). https://arc.aiaa.org/doi/10.2514/6.1984-388
- S. R. Vukelich, S. L. Stoy, K. A. Burns, J. A. Castillo, M. E. Moore, *Missile DATCOM Volume I Final Report*, AFWAL-TR-86-3091, McDonnell Douglas, Dec 1988 (DTIC ADA211086). https://archive.org/details/DTIC_ADA211086
- C. Rosema, J. Doyle, L. Auman, M. Underwood, *MISSILE DATCOM User's Manual 2011 Revision*, AFRL-RB-WP-TR-2011-3071 (DTIC ADA548461). https://apps.dtic.mil/sti/citations/ADA548461 ; text https://archive.org/stream/DTIC_ADA548461/DTIC_ADA548461_djvu.txt
- J. N. Nielsen, "The Present Status and the Future of Missile Aerodynamics", NASA TM-100063 (1988). https://ntrs.nasa.gov/api/citations/19880020389/downloads/19880020389.pdf
- T. J. Sooy, R. Z. Schmidt, "Aerodynamic Predictions, Comparisons, and Validations Using Missile DATCOM (97) and Aeroprediction 98 (AP98)", AIAA 2004-1246; J. Spacecraft Rockets 42(2), 2005, doi 10.2514/1.7814. https://arc.aiaa.org/doi/pdf/10.2514/1.7814
- E. J. Abney, M. A. McDaniel, "High Angle of Attack Aerodynamic Predictions Using Missile Datcom", AIAA 2005-5086. https://paperzz.com/doc/7886467/high-angle-of-attack-aerodynamic-predictions-using-missil...
- D. Abeynayake, A. Agon, "Comparison of computational and semi-empirical aerodynamics tools for making fit-for-purpose modelling decisions", MODSIM2013 (DSTO). https://www.mssanz.org.au/modsim2013/C4/abeynayake.pdf
- H. Wu, M. Gao, W. Song, Z. Jie, Y. Wang, "Accuracy Analysis of Aerodynamic Calculation of Two-dimensional Ballistic correction Projectile based on Missile Datcom", IOP Conf. Ser.: Mater. Sci. Eng. 612 (2019) 032096, doi 10.1088/1757-899X/612/3/032096. https://iopscience.iop.org/article/10.1088/1757-899X/612/3/032096/pdf
- "Accuracy Analysis of Aerodynamic Calculation of 2-D Trajectory Correction Projectile Based on Missile Datcom", Engineering Letters 27(4), EL_27_4_22 (authors not captured). https://www.engineeringletters.com/issues_v27/issue_4/EL_27_4_22.pdf
- H. H. Teo, "Aerodynamic predictions, comparisons, and validations using MissileLab and Missile Datcom (97)", M.S. thesis, Naval Postgraduate School, Dec 2008. https://calhoun.nps.edu/server/api/core/bitstreams/70cbd4f8-10c7-4ec9-913d-be987a5de85f/content
- J. L. Paul, J. D. Vasile, J. DeSpirito, "Comparison of Aeroprediction Methods for Guided Munitions", ARL-TR-9287 (Sep 2021). https://arl.devcom.army.mil/wp-content/uploads/sites/3/ARL-TR-9287.pdf

**Codes: Aeroprediction**
- F. G. Moore, T. C. Hymer, R. M. McInville, *Improved Aeroprediction Code, Part I*, NSWCDD/TR-93/91 (May 1993; AD-A266 015). https://archive.org/details/DTIC_ADA266015
- F. G. Moore, R. M. McInville, T. Hymer, *The 1998 Version of the NSWC Aeroprediction Code: Part I*, NSWCDD/TR-98/1 (Apr 1998; ADA342842). https://archive.org/details/DTIC_ADA342842
- F. G. Moore, T. C. Hymer, *The 2002 Version of the Aeroprediction Code: Part I*, NSWCDD/TR-01/108 (Mar 2002; ADA400445). https://apps.dtic.mil/sti/pdfs/ADA400445.pdf
- F. G. Moore, L. Y. Moore, *The 2009 Version of the Aeroprediction Code: The AP09*, API Report No. 3, Aeroprediction Inc. (Jan 2008; ADA475563). https://archive.org/details/DTIC_ADA475563
- F. G. Moore, R. M. McInville, T. C. Hymer, "A Review of Some Recent New and Improved Semi-Empirical Aeroprediction Methods", RTO-MP-5, paper 25 (Sorrento, May 1998). https://archive.org/stream/DTIC_ADA359244/DTIC_ADA359244_djvu.txt

**Codes: ONERA, FOI**
- P. Denis, "Le code de prévision aérodynamique de l'ONERA : MISSILE", RTO-MP-5, paper 26 (1998), same proceedings URL as above.
- *Status report on the Aeronautical Research Institute of Sweden version of the missile aerodynamics program LARV*, NASA STI 82N18308 (1981). https://ui.adsabs.harvard.edu/abs/1981STIN...8218308W/abstract
- J. Robinson, *Flight Mechanical Modeling of a Precision Guided Mortar Munition*, FOI-R--2618--SE (2010). https://foi.se/en/foi/reports/report-summary.html?reportNo=FOI-R--2618--SE (PDF not fetched)

**Codes: RASAero, OpenRocket, RocketPy, Barrowman**
- C. E. Rogers, D. Cooper, *RASAero II Aerodynamic Analysis and Flight Simulation Program Users Manual*, v1.0.2.0 (Rogers Aeroscience, 2019). http://www.rasaero.com/dloads/RASAero%20II%20Users%20Manual.pdf
- C. E. Rogers, "RASAero II Comparisons with ARCAS Center of Pressure (CP) and Drag Coefficient (CD) Wind Tunnel Data" (slides). https://www.rasaero.com/dloads/RASAero%20II%20Comparisons%20with%20ARCAS%20CP%20and%20CD%20Data.pdf
- Rogers Aeroscience web site (accuracy and calibration statements; data downloads). https://www.rasaero.com/home.htm ; https://www.rasaero.com/dl_aerodynamics.htm ; https://www.rasaero.com/comparisons.htm
- T. J. Rose, "Optimization & Qualification of a Liquid Engine Launch Vehicle Design Using 6DoF Simulations", M.S. thesis, Oregon State Univ. (2021). https://ir.library.oregonstate.edu/downloads/nc580v39d
- S. Niskanen, *Development of an Open Source model rocket simulation software*, M.Sc. thesis, Helsinki Univ. of Technology (2009). https://openrocket.sourceforge.net/thesis.pdf ; technical documentation https://openrocket.sourceforge.net/techdoc.pdf ; lookup tables https://openrocket.readthedocs.io/en/latest/user_guide/advanced_flight_simulation.html
- G. H. Ceotto, R. N. Schmitt, G. F. Alves, L. A. Pezente, B. S. Carmo, "RocketPy: Six Degree-of-Freedom Rocket Trajectory Simulator", J. Aerospace Eng. 34(6), 2021, doi 10.1061/(ASCE)AS.1943-5525.0001331. https://doi.org/10.1061/(ASCE)AS.1943-5525.0001331 ; data https://github.com/RocketPy-Team/RocketPaper ; docs https://docs.rocketpy.org/en/latest/user/aerodynamics/surfaces.html ; Monte Carlo notebook https://docs.rocketpy.org/en/latest/notebooks/monte_carlo_analysis/monte_carlo_analysis.html
- J. S. Barrowman, *The Practical Calculation of the Aerodynamic Characteristics of Slender Finned Vehicles*, Catholic Univ. of America (1967); NASA/TM-2001-209983. https://ntrs.nasa.gov/citations/20010047838
- J. S. Barrowman, J. Barrowman, "The Theoretical Prediction of the Center of Pressure", NARAM-8 (1966), Centuri TIR-33 (via Niskanen's bibliography; not fetched).
- W. C. Pitts, J. N. Nielsen, G. E. Kaattari, "Lift and Center of Pressure of Wing-Body-Tail Combinations at Subsonic, Transonic, and Supersonic Speeds", NACA Report 1307 (1957). https://ntrs.nasa.gov/citations/19930091008 (abstract: lift within ±10 %, CP within about ±0.02 of the body length)
- S. Box, C. M. Bishop, H. Hunt, "Estimating the dynamic and aerodynamic parameters of passively controlled high power rockets for flight simulation" (2009). https://cambridgerocket.sourceforge.net/AerodynamicCoefficients.pdf (source of the Mandell et al. 1973 drag equations, eqs. 41-54)
- S. Box, C. M. Bishop, H. Hunt, "Stochastic Six-Degree-of-Freedom Flight Simulator for Passively Controlled High-Power Rockets", J. Aerospace Eng. 24(1):31-45 (2011), doi 10.1061/(ASCE)AS.1943-5525.0000051. https://pages.hmc.edu/spjut/AdvRoc/PDF/CambridgeRocketSimPaper.pdf
- R. Mandell, G. Caporaso, W. Bengen, *Topics in Advanced Model Rocketry* (MIT Press 1973) [NF; equations via Box 2009].

**Datasets**
- J. C. Ferris, NASA TN D-4013 (1967) and C. D. Babb, D. E. Fuller, NASA TN D-4014 (1967), ARCAS static stability; W. E. Stoney Jr., NASA TR R-100 (1961); C. S. James, R. J. Carros, NACA RM A53D02 (1953); Vought AST/E1R-13319 (1961): list and downloads https://www.rasaero.com/dl_aerodynamics.htm
- C. A. Syvertson, D. H. Dennis, NACA Report 1328 (1957), NTRS 19930091011; J. L. Sims, NASA SP-3004 (1964), NTRS 19640009035; A. D. Dupuis, W. Hathaway, DREV-TM-9703 (1997) (as cited in the repo's `bowshock-reference`).
- J. M. Allen, D. Shaw, W. Sawyer, "Analysis of selected data from the Triservice missile data base", AIAA 89-0478 (1989). https://ntrs.nasa.gov/citations/19890038020

**Uncertainty, calibration, validation**
- M. C. Kennedy, A. O'Hagan, "Bayesian calibration of computer models", J. Royal Statistical Society B 63(3):425-464 (2001).
- C. J. Roy, W. L. Oberkampf, "A comprehensive framework for verification, validation, and uncertainty quantification in scientific computing", Comput. Methods Appl. Mech. Eng. 200(25-28):2131-2144 (2011). http://ftp.demec.ufpr.br/disciplinas/TM798/Artigos_seminarios/roy_oberkampf_2011-verification.pdf
- B. P. Smarslok, A. J. Culler, S. Mahadevan, "Error Quantification and Confidence Assessment of Aerothermal Model Predictions for Hypersonic Aircraft", AFRL-RQ-WP-TP-2013-0273. https://apps.dtic.mil/sti/tr/pdf/ADA595003.pdf
- [NF] W. L. Oberkampf, M. F. Barone, J. Comput. Phys. 217:5-36 (2006); J. Brynjarsdóttir, A. O'Hagan, Inverse Problems 30:114007 (2014); M. C. Kennedy, A. O'Hagan, Biometrika 87:1-13 (2000); A. Vehtari, A. Gelman, J. Gabry, Stat. Comput. 27:1413-1432 (2017); D. R. Roberts et al., Ecography 40:913-929 (2017); A. Gelman, Bayesian Analysis 1(3):515-534 (2006); D. Lewandowski, D. Kurowicka, H. Joe, J. Multivariate Anal. 100:1989-2001 (2009); C. E. Rasmussen, C. K. I. Williams, *Gaussian Processes for Machine Learning* (MIT 2006); R. F. Barber et al., Ann. Statist. 49(1):486-507 (2021); T. Gneiting, A. E. Raftery, J. Amer. Statist. Assoc. 102:359-378 (2007); C. Dwork et al., Science 349:636-638 (2015).

---------------------------------------------------------------------------------------------------------------------------------------

## Appendix A. Method names only (no constants) used in the term table
Allen & Perkins, NACA TR 1048 (1951); Jorgensen, NASA TR R-474 (1977); Van Driest, J. Aero. Sci. 18 (1951); Love, NACA TN 3819 (1957); Diederich, NACA TN 2335; Hoerner, *Fluid-Dynamic Drag* (1965); Gowen & Perkins, NACA TN 2960; Jackson, Sawyer & Smith, NASA TN D-4865; Van Dyke, NACA TN 2744; Malvestuto-Margolis-Ribner NACA TN 1860 / Harmon-Jeffreys NACA TN 2114 (already in docs/aero-references.md).

## Appendix B. The synthetic LOCO experiment (reproduces section 6.5; numpy and scipy)

```python
import numpy as np
from scipy.optimize import minimize
rng=np.random.default_rng(7); K=6; NPT=8
def design(n):
    M=np.sort(rng.uniform(0.5,4.0,size=NPT))
    sub=(M<0.8)*1.; trans=((M>=0.8)&(M<1.3))*1.; lows=((M>=1.3)&(M<2.5))*1.; highs=(M>=2.5)*1.
    base=rng.uniform(0.1,0.3)*np.exp(-0.3*M)*3
    fin=rng.uniform(0.1,0.4)*np.where(M>1,1/np.sqrt(np.maximum(M*M-1,0.2)),0.5)
    return np.stack([sub,trans,lows,highs,base,fin],axis=1)
def make(nc,theta,tau,sig):
    Xs=[];ys=[]
    for c in range(nc):
        X=design(c); b=rng.normal(0,tau); ys.append(X@theta+b+rng.normal(0,sig,size=NPT)); Xs.append(X)
    return Xs,ys
def nll(h,Xs,ys):
    s,t,p=np.exp(h); n=NPT*len(Xs); X=np.vstack(Xs); y=np.concatenate(ys); S=np.zeros((n,n))
    for c in range(len(Xs)):
        sl=slice(c*NPT,(c+1)*NPT); S[sl,sl]=s*s*np.eye(NPT)+t*t*np.ones((NPT,NPT))
    S+=p*p*X@X.T; return 0.5*(np.linalg.slogdet(S)[1]+y@np.linalg.solve(S,y))
def fit(Xs,ys,mode):
    X=np.vstack(Xs); y=np.concatenate(ys)
    if mode=='ols':
        th=np.linalg.lstsq(X,y,rcond=None)[0]; s2=(y-X@th).var()*len(y)/(len(y)-K)
        return th,dict(s=np.sqrt(s2),t=0.,P=np.linalg.pinv(X.T@X)*s2)
    r=minimize(nll,np.log([0.05,0.05,0.1]),args=(Xs,ys),method='Nelder-Mead',options=dict(xatol=1e-3,fatol=1e-4,maxiter=400))
    s,t,p=np.exp(r.x); A=np.eye(K)/p**2; bv=np.zeros(K)
    Si=np.linalg.inv(s*s*np.eye(NPT)+t*t*np.ones((NPT,NPT)))
    for Xc,yc in zip(Xs,ys): A+=Xc.T@Si@Xc; bv+=Xc.T@Si@yc
    P=np.linalg.inv(A); return P@bv,dict(s=s,t=t,P=P)
def loco(nc,reps,theta,tau,sig):
    out={m:[] for m in ('none','ols','hier')}; cov={m:[] for m in out}
    for _ in range(reps):
        Xs,ys=make(nc,theta,tau,sig)
        for k in range(nc):
            trX=[Xs[i] for i in range(nc) if i!=k]; trY=[ys[i] for i in range(nc) if i!=k]
            for m in out:
                if m=='none': th=np.zeros(K); sd=np.concatenate(trY).std()
                elif m=='ols': th,i=fit(trX,trY,'ols'); sd=i['s']
                else:
                    th,i=fit(trX,trY,'hier')
                    sd=np.sqrt(i['t']**2+i['s']**2+np.einsum('ij,jk,ik->i',Xs[k],i['P'],Xs[k]).mean())
                e=ys[k]-Xs[k]@th; out[m].append(np.sqrt((e**2).mean())); cov[m].append(np.mean(np.abs(e)<1.645*sd))
    return {m:(np.mean(out[m]),np.mean(cov[m])) for m in out}
theta=np.array([-0.15,0.12,-0.10,0.0,0.05,-0.08])
for nc in (4,8,16,32): print(nc,loco(nc,12 if nc<=16 else 6,theta,0.06,0.03))
```
