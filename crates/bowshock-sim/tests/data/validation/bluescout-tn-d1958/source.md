# NASA TN D-1958: Blue Scout 609A 1/15-scale model, transonic, with and without fins and base flare, M 0.60-1.03

**Split:** training

## Registry notes

* **Source.** Kelly and Keynton, NASA TN D-1958 (NTRS 19630012011): static six-component tests, Langley 8-foot transonic pressure tunnel (slotted), sting-mounted, M 0.60 to 1.03 (reported only up to 1.03 because of boundary-reflected disturbances beyond), Re 3.18e6 to 4.12e6 per ft converted to per metre (x 3.2808), transition fixed with a 0.1 in carborundum band 3.56 in aft of the apex. Measured wind-tunnel data (kind=wind_tunnel); the digitiser read the summary Figs 7 and 8.
* **Variants** (`vehicle=` tag): `a` body alone, `b` 13.5 deg flare, `c` 16 deg flare, `d` fins, `e` fins + 13.5 deg flare, `f` fins + 16 deg flare, `g` basic configuration (E + antennas + conduits + launch fitting), `i` (G without antennas). Config H (tip controls, 10 deg) is not digitised. Fins only on d-i: four cruciform delta fins.
* **`CNa`** (Fig 8 top panels): the report's CN-alpha slope "measured at alpha = 0", per degree, converted by the digitiser to per radian on the report's S = 0.0388 ft^2 = pi/4 d^2 (d = 2.668 in; checked: 0.03883). `alpha_deg = 0` (tangent slope).
* **`Xcp_cal`**: Fig 8 bottom panel xcp/l times 21.634 (l = 57.72 in overall from the theoretical apex to the fin trailing edge; d = 2.668 in), calibres from the THEORETICAL NOSE-CONE APEX. The real blunt tip is 0.76 in (0.285 cal) behind that apex; the registry geometry is built to the apex (conical nose of the 22 deg cone with `tip_radius` 0.43 in), so no shift is applied. [judgement call: an alternative is a truncated real nose and an Xcp 0.285 cal smaller.] Fins-off configs A, B, C and fins-on D, E, F come from Fig 8(a); G and I from the Fig 7 flagged alpha = 0 points (computed from Cma/CNa at about 0 deg; the digitiser notes the Fig 7 flagged points and the Fig 8(a) curves disagree by 0.01 to 0.05 in xcp/l); G and I are reference anyway.
* **`CA_nobase`** (Fig 8(c) upper panel): axial force at alpha = 0 with the report's adjustment of the model and flare base pressures to free-stream static pressure (base force removed), on pi/4 d^2. Scored for the fins-off configs A, B, C only. `CA_nobase` of the fin-on configs D, E, F (and G, I) is `use=reference`: the 8 deg single-wedge fin has a blunt trailing edge about 0.34 in thick at the root (no FinCrossSection can represent it), the fin base force is probably still in the data, and the flared variants have part of the fin inside the flare. No `CD0` rows (the base force CA,b of Fig 8(c) lower panel was not digitised).
* **Reference rows.** (i) Every row of G and I (antennas, conduits and launch fitting do not exist in Bowshock's protuberance set). (ii) The E `CNa` curve of Fig 8(b) (duplicate of the Fig 8(a) E curve but up to 0.03/deg lower at M <= 0.7: the two curves are a 0-1 deg tangent and a 0-2 deg secant; only the Fig 8(a) curve is scored, per the digitiser's caveat 2). (iii) The Fig 7 alternate Mach 1.03 xcp readings of E and F (F: 19.25 cal against 18.26 from the Fig 8(a) curve; the digitiser flagged this internal inconsistency). (iv) Fin-on `CA_nobase`.
* **Uncertainty.** The digitiser's reading errors (CNa 0.17 to 0.23 per rad = 0.003 to 0.004 per deg; Xcp 0.09 to 0.17 cal; CA 0.006 to 0.01) are the stated values (`u_stated`); the report states no accuracy of its own. The registry floors raise CNa (3 % of the value, 0.07 to 0.37 per rad) and Xcp (0.1 cal) where they are larger. Wall interference and sting effects are not in the uncertainty (the report applies no correction).
* **Geometry gaps** (geometry.toml comments): fin root LE moved forward 0.54 in (0.2 cal) so that the fin TE lies on the body base plane (the real fin TE is 0.54 in aft of the base and the registry needs the fin on the body); fin overlap inside the flare (about 33 % of the fin area), blunt-TE single-wedge fin section (double_wedge used), antennas/conduits/launch fitting, sting, fin-tip controls; nose tip blunting is the spherical tip_radius; A and D cylinders assumed to continue to the 57.18 in base plane (the digitiser's geometry.md stops them at 54.76, which puts the fin root behind the body).
* **Geometry revision (2026-12-08).** The hollow flare skirt is now in the geometry: the flare transitions of the variants b, c, e, f, g and i carry `bore_diameter` (the new open aft end of a tube or transition, `docs/aero-changelog.md`), 0.05 in of wall all round (flare base diameter minus 0.10 in: 3.730 in for the 13.5 deg flare, 3.956 in for the 16 deg one). The report prints no wall thickness (Fig. 1(a)'s end view only shows the rim around the hollow and the first-stage base face inside it), so 0.05 in is a judgement call; it only splits the base into rim and hollow, which sets the base drag (`CD0`). Every scored row (`CNa`, `Xcp_cal`, `CA_nobase`, all with the base force removed) is unchanged by it; the lift and CP of the flare are still the slender-body frustum, which the data exceed (see the changelog's flare-lift check).
* **Peculiarities.** The vehicle is a four-stage launch vehicle: a very slender (fineness 21.6) body with a 2.06 in forebody and a 2.668 in first stage, a large flare in some variants and fins that straddle the flare base. Its strongly non-slender fin/flare interference is expected to be poorly represented by a body+fin build-up, which is the point of scoring it. The digitiser's Fig 8(a) fins-on D/E/F curves lie within 0.005 of each other in xcp/l for M <= 0.75 and their assignment at M >= 0.8 rests on line style and expected ordering (medium confidence). The CNa and CA values quoted in the text for M = 0.8 (0.050/0.104 no fins, 0.184/0.192 fins) agree with the digitised curves; this was cross-checked by the digitiser. I re-checked the shape of Fig 8(a) (p.31 of the PDF) by eye against the stored numbers: CNa of A about 0.045 to 0.05 per deg, flared fins-off curves 0.13 to 0.10 per deg, fins-on curves about 0.2 per deg, xcp/l 0.35 (A), 0.72 to 0.79 (flared), 0.80 to 0.85 (fins on): all consistent.


## Split assignment

Report NTRS 19630012011; category A, 2nd: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NASA TN D-1958 (Blue Scout, 1/15 scale, Langley 8-ft transonic pressure tunnel)

**Citation.** Kelly, Thomas C., and Keynton, Robert J.: *Transonic Wind-Tunnel Investigation of the Static Aerodynamic Characteristics of Several Configurations of the Blue Scout Launch Vehicle.* NASA Technical Note D-1958, National Aeronautics and Space Administration, Langley Research Center, Langley Station, Hampton, Va., Sept. 1963 (manuscript dated June 17, 1963). NTRS ID 19630012011.
**URL.** https://ntrs.nasa.gov/citations/19630012011 (PDF: /tmp/aero-data/_pdf/19630012011.pdf, 43 pdf pages).

**Data type: MEASURED, wind tunnel (static force/moment, six components; body axes), not free flight, not a model.**

## What was used (pdf page numbers; printed page = pdf page - 2)
| Quantity | Figure | pdf page | Method |
|---|---|---|---|
| Geometry | Fig. 1(a),(b) | 11, 12 | printed dimensions + a few scaled/inferred values (see geometry.md) |
| Re per ft vs Mach | Fig. 3 | 15 | curve digitised: 3.18e6 (M .60) ... 4.105e6 (M 1.0), 4.125e6 (M 1.03) (text: 3.18e6 @0.60, 4.12e6 @1.03) |
| CNa (alpha=0, per deg), configs A-F | Fig. 8(a) top panel | 31 | curve digitising, 10 Mach values per curve (0.60,0.65,...,1.0,1.03) |
| CNa configs G, I, E | Fig. 8(b) top panel | 32 | same |
| Xcp/l configs A-F | Fig. 8(a) bottom panel | 31 | same |
| Xcp/l configs G, I (+F, E at 1.03) | Fig. 7(b),(c) flagged alpha=0 points | 29, 30 | symbol centre read at 6x zoom |
| CA (alpha=0), configs A-F | Fig. 8(c) upper panel | 33 | same |
Values quoted in the text cross-checked (all agree with the digitised curves within digitising error): CNa(M=0.8): no fins 0.050 (flare off) -> 0.104 (13.5 deg flare) [digitised 0.0495, 0.103]; with fins 0.184 -> 0.192 [digitised 0.1845, 0.1925]; shift of xcp ~38 % of body length rearward on adding flare to finless body (digitised: 0.353 -> 0.726 at M=0.8, i.e. +37 %).

## Digitising method
Pages rendered with pypdfium2 at 5-6x (~5 px per 0.001 of the 0.1-spaced gridlines for Fig 8). Grid lines located automatically from pixel projections and used for a piecewise-linear axis calibration (Fig 8(a) CNa: 0.05 per 104 px, Mach 0.05 per 103 px; xcp/l: 0.1 per 103 px; CA: 0.1 per 111 px, Mach 0.05 per 110 px). Curves read by (i) column scans / connected-component line fits with grid lines masked, (ii) visual zoomed overlays for overlapping/dashed curves. Curve identity (flare angle, fins on/off) was fixed from line style (legend: solid 0 deg, short dash 13.5 deg, long-dash 16 deg) and from the leader lines of the "Fins on"/"Fins off" brackets in Fig 8(c). A second check overlaid calibrated tick lines on the zoomed figure and compared with the quoted text values.
Number of rows in data.csv: 222 (CNa 90, Xcp 72, CA 60).

## Estimated digitising error (1-sigma, included in the `uncertainty` column)
- CNa: +-0.003 /deg (+-0.17 /rad; ~+-0.15 % of the 0.3/deg axis span) for resolved curves; +-0.004/deg where curves overlap (D/E/F near 0.2, G/I below M 0.95).
- Xcp/l: +-0.004 (A, B, C), +-0.006 (fins-on D/E/F), i.e. +-0.09 / +-0.13 calibers; +-0.008 (Fig 7 flagged symbols).
- CA: +-0.006 (+-0.5 % of the 1.2 axis span); +-0.01 for M=1.0-1.03 where curves are steep.
- Re: +-0.02e6.

## Test conditions / stated accuracy / corrections (report)
- Langley 8-foot transonic pressure tunnel (slotted test section); M = 0.60-1.03; alpha and beta about -6 to +6 deg; Re/ft = 3.18e6 (M 0.60) to 4.12e6 (M 1.03) (Fig 3); transition fixed (No. 80 carborundum band, 3.56 in aft of apex).
- Forces and moments in body axes; coefficients on S = 0.0388 ft^2, d = 2.668 in; moments about 66.3 % of l (38.29 in from the apex). CNa, Cma "per degree, measured at alpha = 0"; xcp/l measured from the theoretical nose apex, based on overall length l = 57.72 in.
- Corrections: subsonic boundary interference in the slotted section considered negligible, none applied; no results given above M = 1.03 because of boundary-reflected disturbances. **Axial force adjusted to free-stream static pressure acting on the model and flare bases (base-pressure force removed), so CA in data.csv is a forebody (base-pressure-free) axial force, and CA,b (Fig 8c lower panel; not digitised) is the base force that was removed.** No sting/support interference correction is mentioned in the report. The report states NO numerical measurement accuracy.

## Caveats
1. Fig 8 is a faired summary of alpha ~ 0 slopes; the report notes flagged points in Fig 7 are *computed* xcp from Cma and CNa at alpha ~ 0. Fig 7 flagged points and Fig 8 curves disagree by up to ~0.01-0.015 in xcp/l (typical) and up to ~0.05 for F at M = 1.03 (0.89 in Fig 7(b) vs ~0.84 in Fig 8(a)); both are given and labelled. xcp/l computed from my digitised CNa and Cma (Fig 8) with xcg = 0.663 l is systematically ~0.01-0.02 higher than the plotted xcp/l - an internal inconsistency of the report's figures, not resolved. Cma is not included in data.csv (not an allowed quantity).
2. Fig 8(b) vs Fig 8(a): the thick lower curve in Fig 8(b) top panel (style of config E) gives CNa 0.169-0.197 /deg, up to 0.03/deg below the E curve in Fig 8(a) (0.19-0.206) at M <= 0.7 (agreement within 0.01 for M >= 0.8). Both are reported (E rows from Fig 8(b) flagged). Fig 4 CN-vs-alpha for E shows CNa~0.21/deg for alpha 0-1 deg but a 0-2 deg secant ~0.177/deg, so definition of "slope at alpha=0" differs between curves (tangent vs secant), probably the cause.
3. Fig 8(a) fins-on curves D/E/F lie within ~0.005 of each other in xcp/l for M <= 0.75; assignment of the three curves for M >= 0.8 rests on line style plus the ordering expected from Cma (D lowest, F highest) - medium confidence. For G/I (Fig 8(b)) CNa overlap below M = 0.95 (identical values stored), xcp for G/I taken only from Fig 7 (alpha = 0 flagged symbols; five Mach numbers 0.6,0.8,0.9,1.0,1.03).
4. Configs A, B, C curves (fins off): the long-dash (16 deg) vs short-dash (13.5 deg) assignment follows the legend and the text value CNa(0.8)=0.104 for 13.5 deg.
5. Possible boundary-reflection effects for M > ~1.0; the report presents data only up to 1.03 and warns of reflected-disturbance influence "from slightly over 1.03". Model is a 1/15 scale 4-stage Blue Scout with large first-stage base flare - strongly non-slender fin/flare interference; this is a specific configuration, not a clean fin-body combination. CA data include fin and flare drag, skin friction with fixed transition, but no protuberances (A-F); no base drag.
6. Not digitised (available in report): CN, Cm, CA, Cma vs alpha (Figs 4, 5, 6, 7 at M = 0.60, 0.80, 0.90, 1.00, 1.03), lateral data (Figs 9-12), tip-control roll effect (Fig 13: rolling-moment coefficient increment ~0.17 for 4 tip controls at 10 deg; not a Clp), CA,b (Fig 8c lower panel), Cma (Fig 8 middle panels), config H.
